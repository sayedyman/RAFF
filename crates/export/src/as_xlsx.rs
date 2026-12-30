//! Spreadsheet (.xlsx, Office Open XML SpreadsheetML): one worksheet per PDF page, in
//! reading order. A detected table becomes rows of cells (a cell spanning grid columns
//! becomes a merged range); other text becomes one row per paragraph in the first
//! column. A cell whose whole text is a plain number is written as a number, so sums
//! work; everything else is inline text, never a formula. Right-to-left pages (Arabic,
//! Hebrew) get a right-to-left sheet view and right-aligned cells, and table columns
//! are mirrored so the first column read stands at the right. Pictures are left out,
//! as in the Word and Markdown exports.

use std::collections::HashMap;

use super::layout::{Item, Page, Table, blocks_are_rtl, items, text_is_rtl};
use crate::Zip;

/// Most worksheets one export writes (a workbook needs at least one); pages past this
/// are appended to the last sheet after a blank row rather than dropped.
const MAX_SHEETS: usize = 256;
/// Most rows one sheet holds (SpreadsheetML's own limit is 1,048,576).
const MAX_ROWS: usize = 1_048_576;
/// Most columns one row writes.
const MAX_COLS: usize = 256;
/// Longest cell text SpreadsheetML allows.
const MAX_CELL_CHARS: usize = 32_767;

/// Escape text for XML content, dropping characters XML 1.0 forbids.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().take(MAX_CELL_CHARS) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || matches!(c as u32, 0xFFFE | 0xFFFF) => {}
            c => out.push(c),
        }
    }
    out
}

/// A plain number as a spreadsheet reads one: optional sign, digits with an optional
/// decimal point (or a leading point), optional exponent. Thousands separators, a
/// trailing percent and currency stay text, so nothing is silently reinterpreted.
fn as_number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() || t.len() > 32 {
        return None;
    }
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let (mantissa, exponent) = match body.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e)),
        None => (body, None),
    };
    let digits = mantissa.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == 0 || !mantissa.chars().all(|c| c.is_ascii_digit() || c == '.') || mantissa.matches('.').count() > 1 {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !e.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
    }
    // A leading zero on a multi-digit integer ("007", a code or a phone part) is text.
    let int_part = mantissa.split('.').next().unwrap_or("");
    if int_part.len() > 1 && int_part.starts_with('0') {
        return None;
    }
    t.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Column letters for a 0-based column (`0` is A, `26` is AA).
fn col_name(mut col: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_else(|_| "A".into())
}

/// One cell to write: text, style index and how many columns it spans.
struct OutCell {
    text: String,
    style: usize,
    span: usize,
}

/// The styles the workbook uses, interned: (bold, italic, size in half-points,
/// colour as RRGGBB or empty, right-aligned, wrapped).
#[derive(Default)]
struct Styles {
    list: Vec<(bool, bool, u32, String, bool, bool)>,
    index: HashMap<(bool, bool, u32, String, bool, bool), usize>,
}

impl Styles {
    fn get(&mut self, bold: bool, italic: bool, size: f64, color: [f64; 3], right: bool, wrap: bool) -> usize {
        let half = if size.is_finite() { (size.clamp(6.0, 72.0) * 2.0).round() as u32 } else { 22 };
        let colour = crate::hex(color).unwrap_or_default();
        let key = (bold, italic, half, colour, right, wrap);
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        // Index 0 is the default cell style every workbook starts with.
        let i = self.list.len() + 1;
        self.list.push(key.clone());
        self.index.insert(key, i);
        i
    }

    fn xml(&self) -> String {
        let mut fonts = String::from("<font><sz val=\"11\"/><name val=\"Calibri\"/></font>");
        let mut xfs = String::from("<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>");
        for (at, (bold, italic, half, colour, right, wrap)) in self.list.iter().enumerate() {
            fonts.push_str("<font>");
            if *bold {
                fonts.push_str("<b/>");
            }
            if *italic {
                fonts.push_str("<i/>");
            }
            fonts.push_str(&format!("<sz val=\"{}\"/>", *half as f64 / 2.0));
            if !colour.is_empty() {
                fonts.push_str(&format!("<color rgb=\"FF{colour}\"/>"));
            }
            fonts.push_str("<name val=\"Calibri\"/></font>");
            let font_id = at + 1;
            let align = match (right, wrap) {
                (true, true) => "<alignment horizontal=\"right\" vertical=\"top\" wrapText=\"1\" readingOrder=\"2\"/>",
                (true, false) => "<alignment horizontal=\"right\" vertical=\"top\" readingOrder=\"2\"/>",
                (false, true) => "<alignment vertical=\"top\" wrapText=\"1\"/>",
                (false, false) => "<alignment vertical=\"top\"/>",
            };
            xfs.push_str(&format!(
                "<xf numFmtId=\"0\" fontId=\"{font_id}\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyAlignment=\"1\">{align}</xf>"
            ));
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
             <fonts count=\"{}\">{fonts}</fonts>\
             <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
             <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
             <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
             <cellXfs count=\"{}\">{xfs}</cellXfs>\
             <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\
             </styleSheet>",
            self.list.len() + 1,
            self.list.len() + 1,
        )
    }
}

/// One worksheet being built: rows of cells, merged ranges and column widths.
#[derive(Default)]
struct Sheet {
    rtl: bool,
    rows: Vec<Vec<OutCell>>,
    merges: Vec<String>,
    widths: Vec<f64>,
}

impl Sheet {
    fn push_row(&mut self, cells: Vec<OutCell>) {
        if self.rows.len() >= MAX_ROWS {
            return;
        }
        let row_no = self.rows.len() + 1;
        let mut col = 0usize;
        for cell in &cells {
            let span = cell.span.max(1);
            if span > 1 && col + span <= MAX_COLS {
                self.merges.push(format!("{}{}:{}{}", col_name(col), row_no, col_name(col + span - 1), row_no));
            }
            // A width from the longest line, held to a readable range.
            let longest = cell.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
            let want = (longest * 1.05 + 2.0).clamp(10.0, 60.0) / span as f64;
            for c in col..(col + span).min(MAX_COLS) {
                if self.widths.len() <= c {
                    self.widths.resize(c + 1, 0.0);
                }
                if want > self.widths[c] {
                    self.widths[c] = want;
                }
            }
            col += span;
            if col >= MAX_COLS {
                break;
            }
        }
        self.rows.push(cells);
    }

    fn xml(&self) -> String {
        let view = if self.rtl { "<sheetView workbookViewId=\"0\" rightToLeft=\"1\"/>" } else { "<sheetView workbookViewId=\"0\"/>" };
        let mut cols = String::new();
        if !self.widths.is_empty() {
            cols.push_str("<cols>");
            for (i, w) in self.widths.iter().enumerate() {
                cols.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{w:.1}\" customWidth=\"1\"/>", i + 1, i + 1));
            }
            cols.push_str("</cols>");
        }
        let mut data = String::from("<sheetData>");
        for (r, cells) in self.rows.iter().enumerate() {
            let row_no = r + 1;
            data.push_str(&format!("<row r=\"{row_no}\">"));
            let mut col = 0usize;
            for cell in cells {
                if col >= MAX_COLS {
                    break;
                }
                let reference = format!("{}{}", col_name(col), row_no);
                if cell.text.trim().is_empty() {
                    // An empty cell still carries its style slot in a merged range.
                    if cell.span > 1 {
                        data.push_str(&format!("<c r=\"{reference}\" s=\"{}\"/>", cell.style));
                    }
                } else if let Some(n) = as_number(&cell.text) {
                    data.push_str(&format!("<c r=\"{reference}\" s=\"{}\"><v>{n}</v></c>", cell.style));
                } else {
                    let preserve = if cell.text.starts_with(char::is_whitespace) || cell.text.ends_with(char::is_whitespace) {
                        " xml:space=\"preserve\""
                    } else {
                        ""
                    };
                    data.push_str(&format!(
                        "<c r=\"{reference}\" s=\"{}\" t=\"inlineStr\"><is><t{preserve}>{}</t></is></c>",
                        cell.style,
                        esc(&cell.text)
                    ));
                }
                col += cell.span.max(1);
            }
            data.push_str("</row>");
        }
        data.push_str("</sheetData>");
        let merges = if self.merges.is_empty() {
            String::new()
        } else {
            format!(
                "<mergeCells count=\"{}\">{}</mergeCells>",
                self.merges.len(),
                self.merges.iter().map(|m| format!("<mergeCell ref=\"{m}\"/>")).collect::<String>()
            )
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
             <sheetViews>{view}</sheetViews>{cols}{data}{merges}</worksheet>"
        )
    }
}

/// A detected table as sheet rows. On a right-to-left page the grid columns were
/// detected by their left edges, so the first column read is the rightmost one:
/// mirror the cells (and each cell's span) so column A holds what is read first,
/// which the right-to-left sheet view then shows at the right.
fn table_rows(table: &Table, rtl: bool, styles: &mut Styles) -> Vec<Vec<OutCell>> {
    table
        .rows
        .iter()
        .map(|row| {
            let mut cells: Vec<OutCell> = row
                .iter()
                .map(|c| OutCell {
                    text: c.text.clone(),
                    style: styles.get(c.bold, c.italic, c.size, c.color, rtl || text_is_rtl(&c.text), true),
                    span: c.span.max(1),
                })
                .collect();
            if rtl {
                cells.reverse();
            }
            cells
        })
        .collect()
}

/// A spreadsheet (.xlsx) of the pages: one sheet per page (`Page 1`, `Page 2`, …),
/// tables as cell grids, other paragraphs as rows. An empty document still gets one
/// empty sheet, as a workbook must have one.
pub fn xlsx(pages: &[Page], title: &str) -> Vec<u8> {
    let mut styles = Styles::default();
    let mut sheets: Vec<Sheet> = Vec::new();
    // items() walks every page with PageBreak between them; the page index here
    // follows the same walk so each sheet knows its page's direction.
    let mut page_no = 0usize;
    let mut sheet = Sheet { rtl: pages.first().is_some_and(|p| blocks_are_rtl(&p.blocks)), ..Sheet::default() };
    let mut sheet_has_content = false;
    for item in items(pages) {
        match item {
            Item::PageBreak => {
                page_no += 1;
                if sheets.len() + 1 < MAX_SHEETS {
                    sheets.push(std::mem::take(&mut sheet));
                    sheet.rtl = pages.get(page_no).is_some_and(|p| blocks_are_rtl(&p.blocks));
                    sheet_has_content = false;
                } else if sheet_has_content {
                    sheet.push_row(Vec::new());
                    sheet_has_content = false;
                }
            }
            Item::Para(runs, level) => {
                let text: String = runs.iter().map(|r| r.text.as_str()).collect();
                let text = text.trim().to_string();
                if text.is_empty() {
                    continue;
                }
                let first = runs.first().map(|r| r.block);
                let (size, bold, italic, color) = match first {
                    Some(b) => (if level > 0 { b.size.max(14.0) } else { b.size }, b.bold || level > 0, b.italic, b.color),
                    None => (11.0, level > 0, false, [0.0; 3]),
                };
                let style = styles.get(bold, italic, size, color, sheet.rtl || text_is_rtl(&text), true);
                sheet.push_row(vec![OutCell { text, style, span: 1 }]);
                sheet_has_content = true;
            }
            Item::Table(table) => {
                for row in table_rows(&table, sheet.rtl, &mut styles) {
                    sheet.push_row(row);
                }
                sheet_has_content = true;
            }
            Item::Img(_) => {}
        }
    }
    sheets.push(sheet);
    if sheets.is_empty() {
        sheets.push(Sheet::default());
    }

    let mut zip = Zip::default();
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
         <Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
         <Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>",
    );
    let mut workbook_sheets = String::new();
    let mut workbook_rels = String::new();
    for i in 0..sheets.len() {
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
            i + 1
        ));
        workbook_sheets.push_str(&format!("<sheet name=\"Page {}\" sheetId=\"{}\" r:id=\"rId{}\"/>", i + 1, i + 1, i + 1));
        workbook_rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>",
            i + 1,
            i + 1
        ));
    }
    content_types.push_str("</Types>");
    let styles_rel = sheets.len() + 1;
    workbook_rels.push_str(&format!(
        "<Relationship Id=\"rId{styles_rel}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    ));
    zip.add("[Content_Types].xml", content_types.as_bytes(), true);
    zip.add(
        "_rels/.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
          <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
          <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
          <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
          <Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/>\
          </Relationships>",
        true,
    );
    zip.add(
        "xl/workbook.xml",
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
             <sheets>{workbook_sheets}</sheets></workbook>"
        )
        .as_bytes(),
        true,
    );
    zip.add(
        "xl/_rels/workbook.xml.rels",
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{workbook_rels}</Relationships>"
        )
        .as_bytes(),
        true,
    );
    zip.add("xl/styles.xml", styles.xml().as_bytes(), true);
    for (i, sheet) in sheets.iter().enumerate() {
        zip.add(&format!("xl/worksheets/sheet{}.xml", i + 1), sheet.xml().as_bytes(), true);
    }
    zip.add(
        "docProps/core.xml",
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
            esc(title)
        )
        .as_bytes(),
        true,
    );
    zip.add(
        "docProps/app.xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
          <Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\">\
          <Application>Raff</Application></Properties>",
        true,
    );
    zip.finish()
}

#[cfg(test)]
mod tests {
    use super::{as_number, col_name};

    #[test]
    fn plain_numbers_are_numbers_and_codes_stay_text() {
        assert_eq!(as_number("42"), Some(42.0));
        assert_eq!(as_number("-3.5"), Some(-3.5));
        assert_eq!(as_number(".5"), Some(0.5));
        assert_eq!(as_number("1e3"), Some(1000.0));
        assert_eq!(as_number("007"), None);
        assert_eq!(as_number("1,000"), None);
        assert_eq!(as_number("50%"), None);
        assert_eq!(as_number("=SUM(A1:A2)"), None);
        assert_eq!(as_number(""), None);
        assert_eq!(as_number("12a"), None);
    }

    #[test]
    fn column_names_run_past_z() {
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(25), "Z");
        assert_eq!(col_name(26), "AA");
        assert_eq!(col_name(27), "AB");
        assert_eq!(col_name(701), "ZZ");
        assert_eq!(col_name(702), "AAA");
    }
}
