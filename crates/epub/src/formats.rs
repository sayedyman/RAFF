//! Reading the other book formats Raff opens in its book reader: CBZ, MOBI
//! (and AZW/AZW3 best-effort) and plain text. Each one is lowered onto the
//! same [`EpubBook`] model the EPUB reader draws, so position, contents,
//! search, dictionary, text-to-speech and Convert work the same for all of
//! them. Everything is local: no network, no external program.
//!
//! Limits, stated plainly: CBZ is images only (a CBR/RAR archive is refused
//! with that said); MOBI text is PalmDOC-decompressed and its HTML reduced to
//! paragraphs, so fixed layout, DRM/encryption and KF8 styling are not kept
//! (encrypted MOBI is refused); TXT keeps paragraphs and detects Arabic
//! Windows-1256 files.

use std::sync::Arc;

use craft_zip::{Archive, Limits};

use crate::{Block, Chapter, EpubBook, EpubError, ImageAsset, Metadata, Run, text_is_rtl};

/// Extensions the book reader opens besides EPUB (lowercase, no dot).
pub const BOOK_EXTENSIONS: [&str; 6] = ["epub", "cbz", "mobi", "azw", "azw3", "txt"];

/// Whether `ext` (any case, no dot) is a book the reader opens.
pub fn is_book_extension(ext: &str) -> bool {
    BOOK_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// Parse any book format the reader opens, by file extension. `stem` names a
/// book whose file carries no title of its own.
pub fn parse_book(bytes: &[u8], extension: &str, stem: &str) -> Result<EpubBook, EpubError> {
    match extension.to_ascii_lowercase().as_str() {
        "epub" => crate::parse(bytes),
        "cbz" => parse_cbz(bytes, stem),
        "mobi" | "azw" | "azw3" => parse_mobi(bytes, stem),
        "txt" => Ok(parse_txt(bytes, stem)),
        other => Err(EpubError::Invalid(format!("Raff cannot open .{other} books yet"))),
    }
}

fn chapter(id: usize, href: String, title: Option<String>, blocks: Vec<Block>) -> Chapter {
    Chapter { id: format!("c{id}"), href, title, linear: true, blocks }
}

fn para(text: &str) -> Block {
    Block::Paragraph { runs: vec![Run::plain(text.to_string())], rtl: text_is_rtl(text) }
}

/// Paragraphs of `text` grouped into chapters of about `per` paragraphs, so a
/// long TXT/MOBI still has a contents list and a saved position that means
/// something. A line that looks like a chapter heading starts a new chapter.
fn chapters_from_text(text: &str, per: usize) -> Vec<Chapter> {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut title: Option<String> = None;
    let mut flush = |blocks: &mut Vec<Block>, title: &mut Option<String>, chapters: &mut Vec<Chapter>| {
        if !blocks.is_empty() {
            let n = chapters.len();
            chapters.push(chapter(n, format!("part-{}.txt", n + 1), title.take(), std::mem::take(blocks)));
        }
    };
    for raw in text.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if is_heading(line) && !blocks.is_empty() {
            flush(&mut blocks, &mut title, &mut chapters);
            title = Some(line.to_string());
            blocks.push(Block::Heading { level: 1, runs: vec![Run::plain(line.to_string())] });
            continue;
        }
        if title.is_none() && is_heading(line) {
            title = Some(line.to_string());
        }
        blocks.push(para(line));
        if blocks.len() >= per {
            flush(&mut blocks, &mut title, &mut chapters);
        }
    }
    flush(&mut blocks, &mut title, &mut chapters);
    if chapters.is_empty() {
        chapters.push(chapter(0, "part-1.txt".into(), None, vec![para("")]));
    }
    chapters
}

fn is_heading(line: &str) -> bool {
    let lower = line.to_lowercase();
    line.chars().count() <= 80
        && (lower.starts_with("chapter ")
            || lower.starts_with("part ")
            || line.starts_with("الفصل")
            || line.starts_with("الباب")
            || line.starts_with("الجزء"))
}

/// Decode book text bytes: UTF-8 (with or without BOM), UTF-16 with BOM, or
/// Windows-1256 for older Arabic text files (the common Arabic TXT encoding).
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    for (bom, little) in [([0xFF, 0xFE], true), ([0xFE, 0xFF], false)] {
        if let Some(rest) = bytes.strip_prefix(&bom) {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
                .collect();
            return String::from_utf16_lossy(&units);
        }
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| cp1256_char(b)).collect(),
    }
}

/// One Windows-1256 byte as a character. ASCII is itself; the Arabic block
/// maps in order, with the punctuation Windows put in the gaps.
fn cp1256_char(b: u8) -> char {
    match b {
        0x00..=0x7F => b as char,
        _ => CP1256_HIGH[(b - 0x80) as usize],
    }
}

const CP1256_HIGH: [char; 128] = [
    '€', 'پ', '‚', 'ƒ', '„', '…', '†', '‡',
    'ˆ', '‰', 'ٹ', '‹', 'Œ', 'چ', 'ژ', 'ڈ',
    'گ', '‘', '’', '“', '”', '•', '–', '—',
    'ک', '™', 'ڑ', '›', 'œ', '\u{200C}', '\u{200D}', 'ں',
    '\u{00A0}', '،', '¢', '£', '¤', '¥', '¦', '§',
    '¨', '©', 'ھ', '«', '¬', '\u{00AD}', '®', '¯',
    '°', '±', '²', '³', '´', 'µ', '¶', '·',
    '¸', '¹', '؛', '»', '¼', '½', '¾', '؟',
    'ہ', 'ء', 'آ', 'أ', 'ؤ', 'إ', 'ئ', 'ا',
    'ب', 'ة', 'ت', 'ث', 'ج', 'ح', 'خ', 'د',
    'ذ', 'ر', 'ز', 'س', 'ش', 'ص', 'ض', '×',
    'ط', 'ظ', 'ع', 'غ', 'ـ', 'ف', 'ق', 'ك',
    'à', 'ل', 'â', 'م', 'ن', 'ه', 'و', 'ç',
    'è', 'é', 'ê', 'ë', 'ى', 'ي', 'î', 'ï',
    'ً', 'ٌ', 'ٍ', 'َ', 'ô', 'ُ', 'ِ', '÷',
    'ّ', 'ù', 'ْ', 'û', 'ü', '\u{200E}', '\u{200F}', 'ے',
];

/// A plain-text book: title from the file name, paragraphs as written.
pub fn parse_txt(bytes: &[u8], stem: &str) -> EpubBook {
    let text = decode_text(bytes).replace("\r\n", "\n").replace('\r', "\n");
    // Wrapped lines (a hard break every ~70 columns) join back into paragraphs;
    // a blank line is the paragraph break the writer meant.
    let mut joined = String::new();
    for block in text.split("\n\n") {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push('\n');
        }
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() > 1 && lines.iter().all(|l| l.chars().count() < 90) && !is_heading(lines[0]) {
            joined.push_str(&lines.join(" "));
        } else {
            joined.push_str(&lines.join("\n"));
        }
    }
    let rtl = text_is_rtl(&joined);
    EpubBook {
        metadata: Metadata {
            title: stem.to_string(),
            language: Some(if rtl { "ar" } else { "en" }.to_string()),
            rtl,
            ..Default::default()
        },
        chapters: chapters_from_text(&joined, 60),
        ..Default::default()
    }
}

/// Natural page order: `page2` before `page10`.
fn natural_key(name: &str) -> Vec<(u8, u64, String)> {
    let mut out = Vec::new();
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut n = c.to_digit(10).unwrap_or(0) as u64;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = n.saturating_mul(10).saturating_add(d as u64);
                chars.next();
            }
            out.push((0, n, String::new()));
        } else {
            let mut s = c.to_lowercase().collect::<String>();
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit() {
                    break;
                }
                s.extend(next.to_lowercase());
                chars.next();
            }
            out.push((1, 0, s));
        }
    }
    out
}

fn image_media_type(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    [(".png", "image/png"), (".jpg", "image/jpeg"), (".jpeg", "image/jpeg"), (".gif", "image/gif"), (".webp", "image/webp"), (".bmp", "image/bmp")]
        .iter()
        .find(|(ext, _)| lower.ends_with(ext))
        .map(|(_, media)| *media)
}

/// A CBZ comic: a ZIP of page images in reading order, one chapter per page
/// so position and progress are pages. ComicInfo.xml title/author when present.
pub fn parse_cbz(bytes: &[u8], stem: &str) -> Result<EpubBook, EpubError> {
    if bytes.starts_with(b"Rar!") {
        return Err(EpubError::Invalid("this is a CBR (RAR) comic; Raff reads CBZ (ZIP) comics".into()));
    }
    let mut archive = Archive::open(bytes, Limits { max_entries: 20_000, max_total_bytes: 1024 << 20 })
        .map_err(|e| EpubError::NotEpub(format!("not a CBZ archive: {e}")))?;
    let mut names: Vec<String> = archive
        .names()
        .map(|n| n.into_owned())
        .filter(|n| !n.ends_with('/') && !n.split('/').any(|p| p.starts_with('.') || p == "__MACOSX"))
        .collect();
    names.sort_by(|a, b| natural_key(a).cmp(&natural_key(b)));
    let (mut title, mut creators) = (stem.to_string(), Vec::new());
    if let Some(info_name) = names.iter().find(|n| n.to_ascii_lowercase().ends_with("comicinfo.xml")).cloned() {
        if let Ok(Some(info)) = archive.read(&info_name, 4 << 20) {
            let info = decode_text(&info);
            if let Some(t) = xml_tag(&info, "Title").filter(|t| !t.is_empty()) {
                title = t;
            }
            if let Some(a) = xml_tag(&info, "Writer").filter(|a| !a.is_empty()) {
                creators.push(a);
            }
        }
    }
    let mut book = EpubBook { metadata: Metadata { title, creators, ..Default::default() }, ..Default::default() };
    for name in names {
        let Some(media) = image_media_type(&name) else { continue };
        let Ok(Some(data)) = archive.read(&name, 64 << 20) else { continue };
        if data.is_empty() {
            continue;
        }
        let index = book.images.len();
        book.images.push(ImageAsset { href: name.clone(), media_type: media.to_string(), bytes: Arc::from(data) });
        let page = book.chapters.len() + 1;
        book.chapters.push(chapter(
            page - 1,
            name,
            Some(format!("Page {page}")),
            vec![Block::Image { image: index, alt: format!("Page {page}") }],
        ));
    }
    if book.chapters.is_empty() {
        return Err(EpubError::Invalid("this CBZ has no page images in it".into()));
    }
    book.cover = Some(0);
    Ok(book)
}

fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(decode_entities(xml[start..end].trim()))
}

/// The entities book HTML actually uses, plus numeric ones.
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find(';').filter(|&e| e <= 12) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn be_u16(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}
fn be_u32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// PalmDOC LZ77, the compression every classic MOBI text record uses.
fn palmdoc_decompress(data: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < data.len() {
        let c = data[i];
        i += 1;
        match c {
            0x00 | 0x09..=0x7F => out.push(c),
            0x01..=0x08 => {
                let take = (c as usize).min(data.len() - i);
                out.extend_from_slice(&data[i..i + take]);
                i += take;
            }
            0x80..=0xBF => {
                if i >= data.len() {
                    break;
                }
                let pair = ((c as usize) << 8) | data[i] as usize;
                i += 1;
                let distance = (pair >> 3) & 0x7FF;
                let length = (pair & 0x7) + 3;
                if distance == 0 || distance > out.len() {
                    continue;
                }
                for _ in 0..length {
                    let at = out.len() - distance;
                    let byte = out[at];
                    out.push(byte);
                }
            }
            _ => {
                out.push(b' ');
                out.push(c ^ 0x80);
            }
        }
    }
}

/// MOBI HTML reduced to plain paragraphs: block tags become breaks, the rest
/// of the markup goes, entities decode.
fn mobi_html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find('>') else { break };
        let tag = tail[1..end].trim().to_ascii_lowercase();
        let name = tag.trim_start_matches('/').split([' ', '/']).next().unwrap_or_default();
        if matches!(name, "p" | "br" | "div" | "h1" | "h2" | "h3" | "h4" | "li" | "mbp:pagebreak" | "blockquote" | "tr") {
            out.push('\n');
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    decode_entities(&out)
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A MOBI/AZW book: PalmDB records, PalmDOC text, EXTH title/author.
pub fn parse_mobi(bytes: &[u8], stem: &str) -> Result<EpubBook, EpubError> {
    let damaged = |what: &str| EpubError::Damaged(format!("this MOBI book is damaged: {what}"));
    if bytes.len() < 78 {
        return Err(damaged("too small to be a MOBI book"));
    }
    // PalmDB header: record count at 76, then 8 bytes per record (offset first).
    let records = be_u16(bytes, 76).ok_or_else(|| damaged("no record list"))? as usize;
    if records == 0 || records > 100_000 {
        return Err(damaged("no records"));
    }
    let offset_of = |index: usize| -> Option<usize> { be_u32(bytes, 78 + index * 8).map(|v| v as usize) };
    let record = |index: usize| -> Option<&[u8]> {
        let start = offset_of(index)?;
        let end = if index + 1 < records { offset_of(index + 1)? } else { bytes.len() };
        bytes.get(start..end.max(start))
    };
    let first = record(0).ok_or_else(|| damaged("the first record is missing"))?;
    if first.len() < 16 {
        return Err(damaged("the first record is too small"));
    }
    let compression = be_u16(first, 0).unwrap_or(0);
    let text_length = be_u32(first, 4).unwrap_or(0) as usize;
    let text_records = be_u16(first, 8).unwrap_or(0) as usize;
    let encryption = be_u16(first, 12).unwrap_or(0);
    if encryption != 0 {
        return Err(EpubError::Encrypted);
    }
    if compression != 1 && compression != 2 {
        return Err(EpubError::Invalid("this MOBI book uses HUFF/CDIC compression, which Raff cannot read yet".into()));
    }
    // MOBI header (at 16) + EXTH: title and author when the book carries them.
    let (mut title, mut creators) = (stem.to_string(), Vec::new());
    let mut encoding_utf8 = true;
    if first.get(16..20) == Some(b"MOBI") {
        if let Some(enc) = be_u32(first, 16 + 12) {
            encoding_utf8 = enc == 65001;
        }
        if let (Some(at), Some(len)) = (be_u32(first, 0x54), be_u32(first, 0x58)) {
            if let Some(name) = first.get(at as usize..(at + len) as usize) {
                let name = decode_text(name).trim().trim_matches('\0').to_string();
                if !name.is_empty() {
                    title = name;
                }
            }
        }
        let header_len = be_u32(first, 20).unwrap_or(0) as usize;
        let exth_at = 16 + header_len;
        if first.get(exth_at..exth_at + 4) == Some(b"EXTH") {
            let count = be_u32(first, exth_at + 8).unwrap_or(0) as usize;
            let mut at = exth_at + 12;
            for _ in 0..count.min(512) {
                let (Some(kind), Some(len)) = (be_u32(first, at), be_u32(first, at + 4)) else { break };
                let len = len as usize;
                if len < 8 || at + len > first.len() {
                    break;
                }
                let value = decode_text(&first[at + 8..at + len]).trim().trim_matches('\0').to_string();
                match kind {
                    100 if !value.is_empty() => creators.push(value),
                    503 if !value.is_empty() => title = value,
                    _ => {}
                }
                at += len;
            }
        }
    }
    let mut raw: Vec<u8> = Vec::with_capacity(text_length.min(64 << 20));
    for index in 1..=text_records.min(records - 1) {
        let Some(data) = record(index) else { break };
        if compression == 2 {
            palmdoc_decompress(data, &mut raw);
        } else {
            raw.extend_from_slice(data);
        }
        if text_length > 0 && raw.len() >= text_length {
            break;
        }
    }
    if text_length > 0 {
        raw.truncate(text_length);
    }
    if raw.is_empty() {
        return Err(damaged("no readable text"));
    }
    let html = if encoding_utf8 {
        String::from_utf8_lossy(&raw).into_owned()
    } else {
        raw.iter().map(|&b| cp1256_char(b)).collect()
    };
    let text = mobi_html_to_text(&html);
    if text.trim().is_empty() {
        return Err(damaged("no readable text"));
    }
    let rtl = text_is_rtl(&text);
    Ok(EpubBook {
        metadata: Metadata {
            title,
            creators,
            language: Some(if rtl { "ar" } else { "en" }.to_string()),
            rtl,
            ..Default::default()
        },
        chapters: chapters_from_text(&text, 60),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_paragraphs_and_arabic_cp1256() {
        let book = parse_txt(b"Chapter 1\n\nHello reader.\nThis line wraps.\n\nSecond paragraph.", "notes");
        assert_eq!(book.metadata.title, "notes");
        assert!(book.chapters[0].blocks.iter().any(|b| b.text().contains("Hello reader. This line wraps.")));
        // "كتاب" in Windows-1256.
        let arabic = parse_txt(&[0xDF, 0xCA, 0xC7, 0xC8], "arabic");
        assert!(arabic.metadata.rtl);
        assert!(arabic.chapters[0].blocks.iter().any(|b| b.text().contains("كتاب")));
    }

    #[test]
    fn cbz_pages_in_natural_order_with_cover() {
        // Build a tiny CBZ with the same zip writer EPUB output uses.
        let mut writer = craft_zip::Writer::new();
        for name in ["page10.png", "page2.png", "page1.png", "ComicInfo.xml"] {
            let data: &[u8] = if name.ends_with(".xml") {
                b"<ComicInfo><Title>Space Tale</Title><Writer>A. Author</Writer></ComicInfo>"
            } else {
                &[0x89, b'P', b'N', b'G']
            };
            writer.add(name, data, craft_zip::Compression::Stored).unwrap();
        }
        let bytes = writer.finish().unwrap();
        let book = parse_cbz(&bytes, "comic").unwrap();
        assert_eq!(book.metadata.title, "Space Tale");
        assert_eq!(book.metadata.creators, ["A. Author"]);
        assert_eq!(book.chapters.len(), 3);
        assert_eq!(book.chapters[1].href, "page2.png");
        assert_eq!(book.cover, Some(0));
        assert!(parse_cbz(b"Rar!\x1a\x07\x00rest", "x").is_err());
    }

    #[test]
    fn mobi_palmdoc_text_and_metadata() {
        // One PalmDOC-compressed text record: literals only, then a back-reference.
        let html = b"<html><body><h1>Chapter 1</h1><p>Hello brave reader, hello brave world.</p></body></html>";
        let mut compressed = Vec::new();
        for chunk in html.chunks(8) {
            compressed.push(chunk.len() as u8);
            compressed.extend_from_slice(chunk);
        }
        // Record 0: PalmDOC header + MOBI header with a full name.
        let mut first = vec![0u8; 16 + 0xE8];
        first[0..2].copy_from_slice(&2u16.to_be_bytes());
        first[4..8].copy_from_slice(&(html.len() as u32).to_be_bytes());
        first[8..10].copy_from_slice(&1u16.to_be_bytes());
        first[16..20].copy_from_slice(b"MOBI");
        first[20..24].copy_from_slice(&0xE8u32.to_be_bytes());
        first[28..32].copy_from_slice(&65001u32.to_be_bytes());
        let name_at = first.len();
        first[0x54..0x58].copy_from_slice(&(name_at as u32).to_be_bytes());
        first[0x58..0x5C].copy_from_slice(&9u32.to_be_bytes());
        first.extend_from_slice(b"Test Book");
        // PalmDB: 78-byte header + two record entries.
        let mut pdb = vec![0u8; 78 + 16];
        pdb[76..78].copy_from_slice(&2u16.to_be_bytes());
        let first_at = pdb.len();
        pdb[78..82].copy_from_slice(&(first_at as u32).to_be_bytes());
        pdb[86..90].copy_from_slice(&((first_at + first.len()) as u32).to_be_bytes());
        pdb.extend_from_slice(&first);
        pdb.extend_from_slice(&compressed);
        let book = parse_mobi(&pdb, "stem").unwrap();
        assert_eq!(book.metadata.title, "Test Book");
        let text: String = book.chapters[0].blocks.iter().map(|b| b.text()).collect::<Vec<_>>().join("\n");
        assert!(text.contains("Hello brave reader"), "{text}");
    }
}
