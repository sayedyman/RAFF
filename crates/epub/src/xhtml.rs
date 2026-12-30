//! XHTML chapter documents to structured blocks. Element semantics only: no CSS is applied,
//! `dir`/`lang` are honoured, and a chapter that is not well-formed XML falls back to a
//! tag-stripping text extraction so the book still opens.

use craft_xml::{El, Node};

use crate::{Block, Run, language_is_rtl, text_is_rtl};

/// Named HTML entities EPUB chapters commonly carry; XML itself only predefines five, so
/// these become numeric references before parsing (anything else unknown is dropped by the
/// parser rather than failing the chapter).
const ENTITIES: &[(&str, &str)] = &[
    ("nbsp", "&#160;"), ("mdash", "&#8212;"), ("ndash", "&#8211;"), ("hellip", "&#8230;"),
    ("lsquo", "&#8216;"), ("rsquo", "&#8217;"), ("ldquo", "&#8220;"), ("rdquo", "&#8221;"),
    ("laquo", "&#171;"), ("raquo", "&#187;"), ("copy", "&#169;"), ("reg", "&#174;"),
    ("trade", "&#8482;"), ("deg", "&#176;"), ("middot", "&#183;"), ("bull", "&#8226;"),
    ("dagger", "&#8224;"), ("Dagger", "&#8225;"), ("permil", "&#8240;"), ("prime", "&#8242;"),
    ("Prime", "&#8243;"), ("euro", "&#8364;"), ("pound", "&#163;"), ("yen", "&#165;"),
    ("cent", "&#162;"), ("sect", "&#167;"), ("para", "&#182;"), ("times", "&#215;"),
    ("divide", "&#247;"), ("plusmn", "&#177;"), ("frac12", "&#189;"), ("frac14", "&#188;"),
    ("frac34", "&#190;"), ("iexcl", "&#161;"), ("iquest", "&#191;"), ("szlig", "&#223;"),
    ("agrave", "&#224;"), ("aacute", "&#225;"), ("eacute", "&#233;"), ("egrave", "&#232;"),
    ("ccedil", "&#231;"), ("ntilde", "&#241;"), ("ouml", "&#246;"), ("uuml", "&#252;"),
    ("auml", "&#228;"), ("aring", "&#229;"), ("oslash", "&#248;"), ("ae", "&#230;"),
    ("oe", "&#339;"), ("alpha", "&#945;"), ("beta", "&#946;"), ("gamma", "&#947;"),
    ("delta", "&#948;"), ("epsilon", "&#949;"), ("lambda", "&#955;"), ("mu", "&#956;"),
    ("pi", "&#960;"), ("sigma", "&#963;"), ("omega", "&#969;"), ("infin", "&#8734;"),
    ("ne", "&#8800;"), ("le", "&#8804;"), ("ge", "&#8805;"), ("approx", "&#8776;"),
    ("minus", "&#8722;"), ("lowast", "&#8727;"), ("radic", "&#8730;"), ("prop", "&#8733;"),
    ("part", "&#8706;"), ("int", "&#8747;"), ("sum", "&#8721;"), ("prod", "&#8719;"),
    ("larr", "&#8592;"), ("uarr", "&#8593;"), ("rarr", "&#8594;"), ("darr", "&#8595;"),
    ("harr", "&#8596;"), ("spades", "&#9824;"), ("clubs", "&#9827;"), ("hearts", "&#9829;"),
    ("diams", "&#9830;"), ("ensp", "&#8194;"), ("emsp", "&#8195;"), ("thinsp", "&#8201;"),
    ("zwnj", "&#8204;"), ("zwj", "&#8205;"), ("lrm", "&#8206;"), ("rlm", "&#8207;"),
    ("shy", "&#173;"), ("macr", "&#175;"), ("acute", "&#180;"), ("uml", "&#168;"),
    ("cedil", "&#184;"), ("ordf", "&#170;"), ("ordm", "&#186;"), ("micro", "&#181;"),
    ("curren", "&#164;"), ("brvbar", "&#166;"), ("not", "&#172;"), ("sup1", "&#185;"),
    ("sup2", "&#178;"), ("sup3", "&#179;"),
];

pub(crate) fn parse_xml(bytes: &[u8]) -> Result<El, craft_xml::Error> {
    let text = String::from_utf8_lossy(bytes);
    let mut fixed = text.into_owned();
    for (name, numeric) in ENTITIES {
        let needle = format!("&{name};");
        if fixed.contains(&needle) {
            fixed = fixed.replace(&needle, numeric);
        }
    }
    craft_xml::Options::local().parse(fixed.as_bytes())
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
}

struct Walker<'a> {
    resolve_image: &'a dyn Fn(&str) -> Option<usize>,
    blocks: Vec<Block>,
    runs: Vec<Run>,
    quote: bool,
    rtl_hint: Option<bool>,
}

impl Walker<'_> {
    fn push_text(&mut self, text: &str, style: Style, href: Option<&str>) {
        // A space before an inline element (`a <strong>bright</strong> day`) lives in the
        // neighbouring text nodes; keep it when the run changes.
        if text.chars().next().is_some_and(|c| c.is_whitespace() && c != '\u{a0}')
            && let Some(last) = self.runs.last_mut()
            && !last.text.ends_with([' ', '\u{a0}'])
        {
            last.text.push(' ');
        }
        let collapsed = collapse(text);
        if collapsed.is_empty() {
            return;
        }
        // Merge into the previous run when the styling matches, keeping one space between.
        if let Some(last) = self.runs.last_mut()
            && last.bold == style.bold
            && last.italic == style.italic
            && last.href.as_deref() == href
        {
            if !last.text.ends_with([' ', '\u{a0}']) && !collapsed.starts_with(' ') {
                last.text.push(' ');
            }
            last.text.push_str(collapsed.trim_start_matches(' '));
            return;
        }
        self.runs.push(Run { text: collapsed, bold: style.bold, italic: style.italic, href: href.map(str::to_string) });
    }

    fn flush(&mut self) {
        let runs = trim_runs(std::mem::take(&mut self.runs));
        if runs.is_empty() {
            return;
        }
        let rtl = self.rtl_hint.unwrap_or_else(|| text_is_rtl(&crate::runs_text(&runs)));
        if self.quote {
            self.blocks.push(Block::Quote { runs, rtl });
        } else {
            self.blocks.push(Block::Paragraph { runs, rtl });
        }
    }

    fn image(&mut self, src: &str, alt: &str) {
        if let Some(image) = (self.resolve_image)(src) {
            self.flush();
            self.blocks.push(Block::Image { image, alt: alt.trim().to_string() });
        } else if !alt.trim().is_empty() {
            self.push_text(alt, Style::default(), None);
        }
    }

    fn inline(&mut self, el: &El, style: Style, href: Option<&str>) {
        for node in &el.children {
            match node {
                Node::Text(t) | Node::CData(t) => self.push_text(t, style, href),
                Node::El(child) => self.element(child, style, href),
                _ => {}
            }
        }
    }

    fn element(&mut self, el: &El, style: Style, href: Option<&str>) {
        let name = el.local().to_ascii_lowercase();
        let saved_hint = self.rtl_hint;
        if let Some(dir) = el.attr("dir") {
            self.rtl_hint = Some(dir.eq_ignore_ascii_case("rtl"));
        } else if let Some(lang) = el.attr_local("lang")
            && language_is_rtl(Some(lang))
        {
            self.rtl_hint = Some(true);
        }
        match name.as_str() {
            "head" | "script" | "style" | "nav" | "title" | "meta" | "link" => {}
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                let level = name.as_bytes()[1] - b'0';
                let outer = std::mem::take(&mut self.runs);
                self.inline(el, Style { bold: true, ..style }, href);
                let runs = trim_runs(std::mem::take(&mut self.runs));
                self.runs = outer;
                if !runs.is_empty() {
                    self.blocks.push(Block::Heading { level, runs });
                }
            }
            "p" | "figcaption" | "caption" | "dt" | "dd" | "summary" => {
                self.flush();
                self.inline(el, style, href);
                self.flush();
            }
            "blockquote" => {
                self.flush();
                let was = self.quote;
                self.quote = true;
                self.inline(el, style, href);
                self.flush();
                self.quote = was;
            }
            "pre" => {
                self.flush();
                let text = el.deep_text();
                for line in text.lines() {
                    if !line.trim().is_empty() {
                        let rtl = self.rtl_hint.unwrap_or_else(|| text_is_rtl(line));
                        self.blocks.push(Block::Paragraph { runs: vec![Run::plain(line.trim_end().to_string())], rtl });
                    }
                }
            }
            "ul" | "ol" => {
                self.flush();
                let mut items = Vec::new();
                let mut depths = Vec::new();
                self.list_items(el, 0, &mut items, &mut depths);
                if !items.is_empty() {
                    self.blocks.push(Block::List { ordered: name == "ol", items, depths });
                }
            }
            "li" => {
                self.flush();
                self.inline(el, style, href);
                self.flush();
            }
            "table" => {
                self.flush();
                for row in el.descendants().filter(|e| e.local().eq_ignore_ascii_case("tr")) {
                    let cells: Vec<String> = row
                        .elements()
                        .filter(|e| matches!(e.local().to_ascii_lowercase().as_str(), "td" | "th"))
                        .map(|e| collapse(&e.deep_text()).trim().to_string())
                        .collect();
                    if cells.iter().any(|c| !c.is_empty()) {
                        let text = cells.join(" | ");
                        let rtl = self.rtl_hint.unwrap_or_else(|| text_is_rtl(&text));
                        self.blocks.push(Block::Paragraph { runs: vec![Run::plain(text)], rtl });
                    }
                }
            }
            "hr" => {
                self.flush();
                self.blocks.push(Block::Rule);
            }
            "img" | "image" => {
                let src = el.attr("src").or_else(|| el.attr_local("href")).unwrap_or_default();
                let alt = el.attr("alt").unwrap_or_default();
                if !src.is_empty() {
                    self.image(src, alt);
                }
            }
            "br" => self.push_text(" ", style, href),
            "strong" | "b" => self.inline(el, Style { bold: true, ..style }, href),
            "em" | "i" | "cite" | "dfn" | "var" => self.inline(el, Style { italic: true, ..style }, href),
            "a" => {
                let target = el.attr("href").filter(|h| !h.starts_with('#'));
                self.inline(el, style, target.or(href));
            }
            "div" | "section" | "article" | "main" | "header" | "footer" | "aside" | "figure" | "body" | "html" | "details" | "address" | "fieldset" | "form" => {
                self.flush();
                self.inline(el, style, href);
                self.flush();
            }
            _ => self.inline(el, style, href),
        }
        self.rtl_hint = saved_hint;
    }

    fn list_items(&mut self, list: &El, depth: u8, items: &mut Vec<Vec<Run>>, depths: &mut Vec<u8>) {
        for li in list.elements().filter(|e| e.local().eq_ignore_ascii_case("li")) {
            let outer = std::mem::take(&mut self.runs);
            for node in &li.children {
                match node {
                    Node::El(child) if matches!(child.local().to_ascii_lowercase().as_str(), "ul" | "ol") => {}
                    Node::Text(t) | Node::CData(t) => self.push_text(t, Style::default(), None),
                    // Block children of an item (`<li><p>…</p></li>`) are item text, not blocks.
                    Node::El(child)
                        if matches!(child.local().to_ascii_lowercase().as_str(), "p" | "div" | "section" | "blockquote") =>
                    {
                        self.inline(child, Style::default(), None);
                        self.push_text(" ", Style::default(), None);
                    }
                    Node::El(child) => self.element(child, Style::default(), None),
                    _ => {}
                }
            }
            let runs = trim_runs(std::mem::take(&mut self.runs));
            self.runs = outer;
            if !runs.is_empty() {
                items.push(runs);
                depths.push(depth);
            }
            for child in li.elements().filter(|e| matches!(e.local().to_ascii_lowercase().as_str(), "ul" | "ol")) {
                self.list_items(child, depth.saturating_add(1).min(8), items, depths);
            }
        }
    }
}

fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    if space && !out.is_empty() {
        out.push(' ');
    }
    out
}

fn trim_runs(mut runs: Vec<Run>) -> Vec<Run> {
    if let Some(first) = runs.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = runs.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    runs.retain(|r| !r.text.is_empty());
    runs
}

/// Blocks of one chapter document. `resolve_image` maps an `img src` as written to an index
/// into the book's images.
pub(crate) fn chapter_blocks(bytes: &[u8], book_rtl: bool, resolve_image: &dyn Fn(&str) -> Option<usize>) -> Vec<Block> {
    match parse_xml(bytes) {
        Ok(root) => {
            let mut walker = Walker { resolve_image, blocks: Vec::new(), runs: Vec::new(), quote: false, rtl_hint: book_rtl.then_some(true) };
            walker.element(&root, Style::default(), None);
            walker.flush();
            walker.blocks
        }
        Err(_) => fallback_blocks(bytes),
    }
}

/// A chapter that is not well-formed XML (some EPUB 2 books ship loose HTML): strip tags,
/// keep paragraph-ish breaks, decode the common entities.
fn fallback_blocks(bytes: &[u8]) -> Vec<Block> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for t in chars.by_ref() {
                if t == '>' {
                    break;
                }
                tag.push(t);
            }
            let name = tag.trim_start_matches('/').split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
            if matches!(name.as_str(), "p" | "div" | "br" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "blockquote") {
                out.push('\n');
            }
        } else {
            out.push(c);
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    decoded
        .lines()
        .map(|l| collapse(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let rtl = text_is_rtl(&l);
            Block::Paragraph { runs: vec![Run::plain(l)], rtl }
        })
        .collect()
}
