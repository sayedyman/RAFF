//! Reading an EPUB archive: container → OPF → manifest/spine → chapters, nav or NCX, cover.

use std::collections::HashMap;
use std::sync::Arc;

use craft_xml::El;
use craft_zip::{Archive, Limits};

use crate::xhtml::{chapter_blocks, parse_xml};
use crate::{Chapter, EpubBook, EpubError, ImageAsset, Metadata, TocEntry, language_is_rtl};

const MAX_ENTRIES: u64 = 20_000;
const MAX_TOTAL: u64 = 512 << 20;
const MAX_XML: u64 = 16 << 20;
const MAX_CHAPTER: u64 = 32 << 20;
const MAX_IMAGE: u64 = 64 << 20;

#[derive(Default)]
struct ManifestItem {
    href: String,
    media_type: String,
    properties: String,
}

/// Percent-decode and resolve `href` against the directory of `base` (both archive paths),
/// normalizing `.`/`..` without ever escaping the archive root. Fragments are dropped here;
/// callers that need them split first.
pub(crate) fn resolve(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or_default();
    let decoded = percent_decode(href);
    let mut parts: Vec<&str> = Vec::new();
    if !decoded.starts_with('/') {
        if let Some(dir) = base.rsplit_once('/') {
            parts.extend(dir.0.split('/').filter(|p| !p.is_empty()));
        }
    }
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read(archive: &mut Archive<'_>, name: &str, max: u64) -> Result<Option<Vec<u8>>, EpubError> {
    archive.read(name, max).map_err(|e| EpubError::Damaged(e.to_string()))
}

fn read_xml(archive: &mut Archive<'_>, name: &str) -> Result<Option<El>, EpubError> {
    match read(archive, name, MAX_XML)? {
        Some(bytes) => parse_xml(&bytes).map(Some).map_err(|e| EpubError::Damaged(format!("{name}: {e}"))),
        None => Ok(None),
    }
}

fn child_text(el: &El, local: &str) -> Option<String> {
    el.children(craft_xml::Local(local)).next().map(|c| c.deep_text().trim().to_string()).filter(|t| !t.is_empty())
}

/// Parse an EPUB 2 or 3 file's bytes into a book. Encrypted books are refused.
pub fn parse(bytes: &[u8]) -> Result<EpubBook, EpubError> {
    let mut archive = Archive::open(bytes, Limits { max_entries: MAX_ENTRIES, max_total_bytes: MAX_TOTAL })
        .map_err(|e| EpubError::NotEpub(e.to_string()))?;

    if archive.contains("META-INF/encryption.xml") {
        // Font obfuscation also writes encryption.xml; only refuse when a content document
        // or image is encrypted, which is what makes the book unreadable.
        if let Some(enc) = read_xml(&mut archive, "META-INF/encryption.xml")? {
            let encrypted_content = enc.descendants().any(|e| {
                e.local() == "CipherReference"
                    && e.attr("URI").is_some_and(|u| {
                        let u = u.to_ascii_lowercase();
                        u.ends_with(".xhtml") || u.ends_with(".html") || u.ends_with(".htm") || u.ends_with(".xml")
                    })
            });
            if encrypted_content {
                return Err(EpubError::Encrypted);
            }
        }
    }

    let container = read_xml(&mut archive, "META-INF/container.xml")?
        .ok_or_else(|| EpubError::Missing("META-INF/container.xml".into()))?;
    let opf_path = container
        .descendants()
        .find(|e| e.local() == "rootfile")
        .and_then(|e| e.attr("full-path").map(str::to_string))
        .ok_or_else(|| EpubError::Missing("a rootfile in container.xml".into()))?;
    let opf = read_xml(&mut archive, &opf_path)?.ok_or_else(|| EpubError::Missing(opf_path.clone()))?;

    let mut metadata = Metadata::default();
    let mut cover_id: Option<String> = None;
    if let Some(meta) = opf.child(craft_xml::Local("metadata")) {
        metadata.title = child_text(meta, "title").unwrap_or_default();
        metadata.creators = meta
            .children(craft_xml::Local("creator"))
            .map(|c| c.deep_text().trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        metadata.language = child_text(meta, "language");
        metadata.identifier = child_text(meta, "identifier");
        metadata.publisher = child_text(meta, "publisher");
        metadata.description = child_text(meta, "description");
        for m in meta.children(craft_xml::Local("meta")) {
            if m.attr("name") == Some("cover") {
                cover_id = m.attr("content").map(str::to_string);
            }
        }
    }

    let mut manifest: HashMap<String, ManifestItem> = HashMap::new();
    let mut nav_id: Option<String> = None;
    let mut ncx_id: Option<String> = None;
    if let Some(mf) = opf.child(craft_xml::Local("manifest")) {
        for item in mf.children(craft_xml::Local("item")) {
            let (Some(id), Some(href)) = (item.attr("id"), item.attr("href")) else { continue };
            let properties = item.attr("properties").unwrap_or_default().to_string();
            if properties.split_whitespace().any(|p| p == "nav") {
                nav_id = Some(id.to_string());
            }
            if properties.split_whitespace().any(|p| p == "cover-image") {
                cover_id = Some(id.to_string());
            }
            let media_type = item.attr("media-type").unwrap_or_default().to_string();
            if media_type == "application/x-dtbncx+xml" {
                ncx_id = Some(id.to_string());
            }
            manifest.insert(id.to_string(), ManifestItem { href: resolve(&opf_path, href), media_type, properties });
        }
    }
    if manifest.is_empty() {
        return Err(EpubError::Missing("a manifest in the OPF".into()));
    }

    let spine = opf.child(craft_xml::Local("spine"));
    let progression = spine.and_then(|s| s.attr("page-progression-direction")).map(str::to_string);
    if ncx_id.is_none() {
        ncx_id = spine.and_then(|s| s.attr("toc")).map(str::to_string);
    }
    metadata.rtl = match progression.as_deref() {
        Some("rtl") => true,
        Some("ltr") => false,
        _ => language_is_rtl(metadata.language.as_deref()),
    };

    // Images first, so chapters can reference them by index. Only manifest images that are
    // actually present are carried; a missing image never fails the book.
    let mut images: Vec<ImageAsset> = Vec::new();
    let mut image_index: HashMap<String, usize> = HashMap::new();
    for item in manifest.values() {
        if item.media_type.starts_with("image/") && !image_index.contains_key(&item.href) {
            if let Some(data) = read(&mut archive, &item.href, MAX_IMAGE)? {
                image_index.insert(item.href.clone(), images.len());
                images.push(ImageAsset { href: item.href.clone(), media_type: item.media_type.clone(), bytes: Arc::from(data) });
            }
        }
    }
    let cover = cover_id
        .as_ref()
        .and_then(|id| manifest.get(id))
        .and_then(|item| image_index.get(&item.href).copied())
        // EPUB 2 books sometimes only name the cover in the guide.
        .or_else(|| {
            opf.child(craft_xml::Local("guide"))
                .and_then(|g| g.children(craft_xml::Local("reference")).find(|r| r.attr("type") == Some("cover")))
                .and_then(|r| r.attr("href"))
                .and_then(|href| image_index.get(&resolve(&opf_path, href)).copied())
        });

    let toc = read_toc(&mut archive, &manifest, nav_id.as_deref(), ncx_id.as_deref())?;
    let toc_titles: HashMap<String, String> = flatten_toc(&toc).into_iter().collect();

    let mut chapters = Vec::new();
    if let Some(spine) = spine {
        for itemref in spine.children(craft_xml::Local("itemref")) {
            let Some(idref) = itemref.attr("idref") else { continue };
            let Some(item) = manifest.get(idref) else { continue };
            if !matches!(item.media_type.as_str(), "application/xhtml+xml" | "text/html" | "") {
                continue;
            }
            let linear = itemref.attr("linear") != Some("no");
            let Some(data) = read(&mut archive, &item.href, MAX_CHAPTER)? else { continue };
            let chapter_href = item.href.clone();
            let blocks = chapter_blocks(&data, metadata.rtl, &|src| {
                image_index.get(&resolve(&chapter_href, src)).copied()
            });
            let title = blocks
                .iter()
                .find_map(|b| match b {
                    crate::Block::Heading { runs, .. } => Some(crate::runs_text(runs)),
                    _ => None,
                })
                .or_else(|| toc_titles.get(&item.href).cloned());
            chapters.push(Chapter { id: idref.to_string(), href: item.href.clone(), title, linear, blocks });
        }
    }
    if chapters.is_empty() {
        return Err(EpubError::Missing("readable chapters in the spine".into()));
    }
    if metadata.title.is_empty() {
        metadata.title = chapters.iter().find_map(|c| c.title.clone()).unwrap_or_else(|| "Untitled".into());
    }

    Ok(EpubBook { metadata, chapters, toc, cover, images })
}

fn flatten_toc(toc: &[TocEntry]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in toc {
        out.push((entry.href.split('#').next().unwrap_or_default().to_string(), entry.title.clone()));
        out.extend(flatten_toc(&entry.children));
    }
    out
}

fn read_toc(
    archive: &mut Archive<'_>,
    manifest: &HashMap<String, ManifestItem>,
    nav_id: Option<&str>,
    ncx_id: Option<&str>,
) -> Result<Vec<TocEntry>, EpubError> {
    if let Some(item) = nav_id.and_then(|id| manifest.get(id))
        && let Some(nav) = read_xml(archive, &item.href)?
    {
        let toc = nav_toc(&nav, &item.href);
        if !toc.is_empty() {
            return Ok(toc);
        }
    }
    if let Some(item) = ncx_id.and_then(|id| manifest.get(id))
        && let Some(ncx) = read_xml(archive, &item.href)?
        && let Some(map) = ncx.child(craft_xml::Local("navMap"))
    {
        return Ok(map.children(craft_xml::Local("navPoint")).map(|p| ncx_entry(p, &item.href)).collect());
    }
    Ok(Vec::new())
}

fn nav_toc(nav: &El, base: &str) -> Vec<TocEntry> {
    // The toc nav is the one typed `toc`; without types, the first nav with a list.
    let navs: Vec<&El> = nav.descendants().filter(|e| e.local() == "nav").collect();
    let chosen = navs
        .iter()
        .find(|n| n.attr_local("type").is_some_and(|t| t.split_whitespace().any(|w| w == "toc")))
        .or_else(|| navs.first())
        .copied();
    let Some(chosen) = chosen else { return Vec::new() };
    let Some(list) = chosen.descendants().find(|e| e.local() == "ol" || e.local() == "ul") else { return Vec::new() };
    nav_items(list, base)
}

fn nav_items(list: &El, base: &str) -> Vec<TocEntry> {
    list.elements()
        .filter(|e| e.local() == "li")
        .filter_map(|li| {
            let link = li.elements().find(|e| e.local() == "a" || e.local() == "span")?;
            let title = link.deep_text().trim().to_string();
            if title.is_empty() {
                return None;
            }
            let href = link.attr("href").map(|h| {
                let (path, fragment) = match h.split_once('#') {
                    Some((p, f)) => (p, Some(f)),
                    None => (h, None),
                };
                let resolved = resolve(base, path);
                match fragment {
                    Some(f) => format!("{resolved}#{f}"),
                    None => resolved,
                }
            });
            let children = li
                .elements()
                .find(|e| e.local() == "ol" || e.local() == "ul")
                .map(|sub| nav_items(sub, base))
                .unwrap_or_default();
            Some(TocEntry { title, href: href.unwrap_or_default(), children })
        })
        .collect()
}

fn ncx_entry(point: &El, base: &str) -> TocEntry {
    let title = point
        .child(craft_xml::Local("navLabel"))
        .and_then(|l| child_text(l, "text"))
        .unwrap_or_default();
    let href = point
        .child(craft_xml::Local("content"))
        .and_then(|c| c.attr("src"))
        .map(|src| {
            let (path, fragment) = match src.split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (src, None),
            };
            let resolved = resolve(base, path);
            match fragment {
                Some(f) => format!("{resolved}#{f}"),
                None => resolved,
            }
        })
        .unwrap_or_default();
    let children = point.children(craft_xml::Local("navPoint")).map(|p| ncx_entry(p, base)).collect();
    TocEntry { title, href, children }
}
