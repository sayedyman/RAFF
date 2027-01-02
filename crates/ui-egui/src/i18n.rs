//! UI localisation. Strings in code stay English and are the default lookup keys; the craft-i18n
//! catalogs map them to display text at render time. Command ids, document text, file names, the
//! control channel, the CLI and MCP never see translated text, so agents and scripts are
//! unaffected. A string without a translation is shown in English, so coverage can grow
//! incrementally, and a missing translation never fails a build, a test or a release.
//!
//! The catalogs live in [storytold/craft-i18n](https://github.com/storytold/craft-i18n)
//! (`locales/<code>/common.tsv`, shared by the Crafting Apps, and `pdfcraft.tsv`), not in this
//! repository. `build.rs` embeds them from `CRAFT_I18N_DIR` (CI and releases check out the commit
//! in `craft-i18n.rev`); without it the build is English only. Lookup, fallback (PdfCraft's rows
//! over shared ones), plural forms (CLDR) and language names are the `craft-i18n` crate's
//! (craft-libs). Which languages are offered, how the system locale picks one, right to left and
//! `{name}` placeholders stay here.
//!
//! # Adding or changing a translation
//! In craft-i18n: add rows to `locales/<code>/pdfcraft.tsv` (its `docs/integration.md`). They show
//! here once `craft-i18n.rev` moves to a commit that has them. A feature PR here adds the English
//! only.
//!
//! # Adding a language
//! 1. craft-i18n gets `locales/<code>/pdfcraft.tsv` with its `@id language.name` row.
//! 2. Add one row to [`LANGUAGES`] (code, right to left), and its English name to
//!    [`Lang::english_name`].
//! 3. Nothing in packaging: Raff ships a Linux desktop entry only
//!    (`packaging/raff/online.sayedportfolio.raff.desktop`), with no per-language list.
//!
//! The Preferences dropdown and the system-locale match pick it up from there.
//!
//! # Looking strings up
//! - `tl!` / [`t`]: a plain string in the current language. [`tr`]: in a given one.
//! - [`tr_ctx`] (`tl_ctx!` in UI code): when one English word needs different translations.
//! - [`tr_id`]: a command-id keyed string with the English label as fallback (menu items), so a
//!   translation survives rewording of the English text and can differ per command.
//! - [`trn`]: plural-aware (`{n}` is filled in). [`fmt`]: fill `{name}` placeholders after [`tr`];
//!   translators may reorder placeholders freely.

use std::cell::Cell;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, OnceLock};

use craft_i18n::I18n;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The embedded catalogs, offering exactly the languages in [`LANGUAGES`]. Built on first use; a
/// locale is parsed on its first lookup.
static I18N: LazyLock<Arc<I18n>> = LazyLock::new(host_catalogs);

/// A catalog instance for one app host. Its date format follows that app's preferences without
/// changing another app's date format, or the process-wide catalogs used for app text.
pub fn host_catalogs() -> Arc<I18n> {
    let offered: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
    let (i18n, problems) = I18n::new(CRAFT_I18N, &offered);
    for problem in problems {
        log::warn!("interface catalogs: {problem}");
    }
    Arc::new(i18n)
}

/// The embedded catalogs, shared with the framework's host.
pub fn shared() -> Arc<I18n> {
    Arc::clone(&I18N)
}

/// The English name for a BCP 47 language code, used when a picker's fonts cannot draw the
/// language's native name (including date-format languages in builds without `craft-i18n`).
pub fn english_name_for_code(code: &str) -> &str {
    match code {
        "en" => "English",
        "he" => "Hebrew",
        "ja" => "Japanese",
        "zh-hans" => "Simplified Chinese",
        "zh-hant" => "Traditional Chinese",
        "cs" => "Czech",
        "pt-br" => "Portuguese (Brazil)",
        "de" => "German",
        "es" => "Spanish",
        "fr" => "French",
        "ru" => "Russian",
        "kk" => "Kazakh",
        "bg" => "Bulgarian",
        "te" => "Telugu",
        "hu" => "Hungarian",
        "uk" => "Ukrainian",
        "it" => "Italian",
        "ar" => "Arabic",
        "ckb" => "Central Kurdish",
        "fa" => "Persian",
        "pl" => "Polish",
        "sl" => "Slovenian",
        "bs" => "Bosnian",
        "el" => "Greek",
        "tr" => "Turkish",
        "lt" => "Lithuanian",
        "id" => "Indonesian",
        "vi" => "Vietnamese",
        "fi" => "Finnish",
        "nb" => "Norwegian Bokmål",
        "sq" => "Albanian",
        "th" => "Thai",
        "ca" => "Catalan",
        "ro" => "Romanian",
        "lo" => "Lao",
        "hi" => "Hindi",
        "ko" => "Korean",
        other => other,
    }
}

/// The `language` preference value that follows the system locale.
pub const AUTO: &str = "auto";

/// One UI language PdfCraft offers, when its catalogs are embedded: what the app needs beyond
/// them. Its name and translations come from craft-i18n.
pub struct LangInfo {
    /// BCP 47 code, lowercase (`ja`, `zh-hans`, `pt-br`). Also the `language` preference value and
    /// the craft-i18n locale.
    pub code: &'static str,
    /// The language is written right to left. Catalogs stay in logical order: the egui 0.37 fork
    /// owns bidi shaping/reordering (E5/E12), so preordering here would reverse Arabic twice.
    pub rtl: bool,
}

/// How many languages [`LANGUAGES`] lists.
const LANGUAGE_COUNT: usize = 37;

/// The languages PdfCraft offers. English first: it is the fallback and the source language.
pub static LANGUAGES: [LangInfo; LANGUAGE_COUNT] = [
    LangInfo { code: "en", rtl: false },
    // Hebrew; every `he-*` locale resolves here. Right to left like Arabic: see `LangInfo::rtl`.
    LangInfo { code: "he", rtl: true },
    LangInfo { code: "ja", rtl: false },
    // Simplified Chinese; `zh`, `zh-CN`, `zh-SG` and `zh-Hans-*` locales resolve here (see `candidates`).
    LangInfo { code: "zh-hans", rtl: false },
    // Traditional Chinese in the vocabulary used in Taiwan; `zh-TW`, `zh-HK`, `zh-MO` and `zh-Hant-*`
    // locales all resolve here (see `candidates`).
    LangInfo { code: "zh-hant", rtl: false },
    LangInfo { code: "cs", rtl: false },
    // Brazilian Portuguese; `pt`, `pt-BR` and `pt-PT` locales all resolve here (see `candidates`).
    LangInfo { code: "pt-br", rtl: false },
    // German (informal "du"); every `de-*` locale (`de-DE`, `de-AT`, `de-CH` ...) resolves here.
    LangInfo { code: "de", rtl: false },
    // Spanish (European vocabulary); every `es-*` locale (`es-ES`, `es-MX`, `es-419` ...) resolves here.
    LangInfo { code: "es", rtl: false },
    // French; every `fr-*` locale (`fr-FR`, `fr-CA`, `fr-BE` ...) resolves here.
    LangInfo { code: "fr", rtl: false },
    // Russian; every `ru-*` locale (`ru-RU`, `ru-BY`, `ru-KZ` ...) resolves here.
    LangInfo { code: "ru", rtl: false },
    // Kazakh; every `kk-*` locale (`kk-KZ`, `kk-KZ.UTF-8`) resolves here.
    LangInfo { code: "kk", rtl: false },
    // Bulgarian; every `bg-*` locale (`bg-BG`) resolves here.
    LangInfo { code: "bg", rtl: false },
    // Telugu; every `te-*` locale (`te-IN`) resolves here.
    LangInfo { code: "te", rtl: false },
    // Hungarian; every `hu-*` locale (`hu-HU`) resolves here.
    LangInfo { code: "hu", rtl: false },
    // Ukrainian; every `uk-*` locale (`uk-UA`, `uk_UA.UTF-8`) resolves here.
    LangInfo { code: "uk", rtl: false },
    // Italian; every `it-*` locale (`it-IT`) resolves here.
    LangInfo { code: "it", rtl: false },
    // Arabic (Modern Standard, Western digits); every `ar-*` locale (`ar-MA`, `ar-EG`, `ar-SA` ...)
    // resolves here. Right to left: see `LangInfo::rtl`.
    LangInfo { code: "ar", rtl: true },
    // Central Kurdish (Sorani); every `ckb-*` locale (`ckb-IQ`, `ckb-IR`) resolves here. Right to
    // left like Arabic: see `LangInfo::rtl`. CLDR `ckb` counts have two forms (one, other).
    LangInfo { code: "ckb", rtl: true },
    // Persian (Farsi); every `fa-*` locale (`fa-IR`, `fa_IR.UTF-8`, `fa-AF` ...) resolves here. Right
    // to left like Arabic: see `LangInfo::rtl`. CLDR `fa` counts have two forms (one: i = 0 or n = 1,
    // other), which for whole counts is the French rule, so `@plural` entries list two forms.
    LangInfo { code: "fa", rtl: true },
    // Polish; every `pl-*` locale (`pl-pl`, `pl_pl.UTF-8`) resolves here.
    LangInfo { code: "pl", rtl: false },
    // Slovene; every `sl-*` locale (`sl-SI`) resolves here. Four plural forms (one, two, few, other).
    LangInfo { code: "sl", rtl: false },
    // Bosnian (Latin script, Ijekavian); every `bs-*` locale (`bs-BA`, `bs_BA.UTF-8`, `bs-Latn-BA`)
    // resolves here. Three plural forms (one, few, other).
    LangInfo { code: "bs", rtl: false },
    LangInfo { code: "el", rtl: false },
    // Turkish; every `tr-*` locale (`tr-TR`, `tr_TR.UTF-8`) resolves here. CLDR `tr` has two forms
    // (one, other); the catalog's counted nouns read the same in both, so its `@plural` rows repeat
    // the one form.
    LangInfo { code: "tr", rtl: false },
    // Lithuanian; every `lt-*` locale (`lt-LT`, `lt_LT.UTF-8`) resolves here. Three plural forms (one, few, other).
    LangInfo { code: "lt", rtl: false },
    // Indonesian; every `id-*` locale (`id-ID`, `id_ID.UTF-8`) resolves here. CLDR `id` counts have
    // one form ("other"), so `@plural` entries list a single form.
    LangInfo { code: "id", rtl: false },
    // Vietnamese; every `vi-*` locale (`vi-VN`, `vi_VN.UTF-8`) resolves here. CLDR `vi` counts have
    // one form ("other"), so `@plural` entries list a single form.
    LangInfo { code: "vi", rtl: false },
    // Finnish; every `fi-*` locale (`fi-FI`, `fi_FI.UTF-8`) resolves here. Two plural forms (one, other):
    // the partitive singular follows any number but 1 (`1 sivu`, `2 sivua`).
    LangInfo { code: "fi", rtl: false },
    // Albanian; every `sq-*` locale (`sq-AL`, `sq_AL.UTF-8`, `sq-XK`) resolves here. One/other plural, like English.
    LangInfo { code: "sq", rtl: false },
    // Thai; every `th-*` locale (`th-TH`, `th_TH.UTF-8`) resolves here. No grammatical plural.
    LangInfo { code: "th", rtl: false },
    // Catalan; every `ca-*` locale (`ca-ES`, `ca_ES.UTF-8`, `ca_ES@valencia`) resolves here.
    LangInfo { code: "ca", rtl: false },
    // Romanian; every `ro-*` locale (`ro-RO`, `ro_RO.UTF-8`, `ro-MD`) resolves here. Three plural forms (one, few, other).
    LangInfo { code: "ro", rtl: false },
    // Lao; every `lo-*` locale (`lo-LA`, `lo_LA.UTF-8` ...) resolves here.
    LangInfo { code: "lo", rtl: false },
    // Hindi; every `hi-*` locale (`hi-IN`, `hi_IN.UTF-8`) resolves here. CLDR `hi` has "one"
    // (0 and 1) and "other", but the catalog's nouns are the same in both ("{n} पृष्ठ"), so its
    // `@plural` rows repeat the one form.
    LangInfo { code: "hi", rtl: false },
    // Korean; every `ko-*` locale (`ko-KR`, `ko_KR.UTF-8`) resolves here. CLDR `ko` counts have
    // one form ("other"), so `@plural` entries list a single form.
    LangInfo { code: "ko", rtl: false },
    // Norwegian Bokmål; every `nb-*` locale resolves here, and so do general Norwegian (`no-*`) and
    // Nynorsk (`nn-*`), which have no catalog of their own (see `candidates`).
    LangInfo { code: "nb", rtl: false },
];

/// Per language of [`LANGUAGES`], the (context, source) keys of PdfCraft's own catalog as written
/// (escaped), read on first use ([`Lang::has_own`]).
static OWN_ROWS: [OnceLock<HashSet<(&'static str, &'static str)>>; LANGUAGE_COUNT] = [const { OnceLock::new() }; LANGUAGE_COUNT];

/// A language the UI can be shown in: English, or one of [`LANGUAGES`] whose catalogs are
/// embedded.
#[derive(Clone, Copy)]
pub struct Lang {
    lang: craft_i18n::Lang,
    /// The catalogs it is looked up in: the embedded ones ([`I18N`]), or a test fixture's.
    catalogs: Option<&'static I18n>,
}

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lang({})", self.code())
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Self) -> bool {
        self.code() == other.code()
    }
}

impl Eq for Lang {}

impl Lang {
    pub const EN: Lang = Lang { lang: craft_i18n::Lang::EN, catalogs: None };

    fn i18n(self) -> &'static I18n {
        self.catalogs.unwrap_or_else(|| &**LazyLock::force(&I18N))
    }

    fn info(self) -> Option<&'static LangInfo> {
        let code = self.code();
        LANGUAGES.iter().find(|l| l.code == code)
    }

    pub fn code(self) -> &'static str {
        self.i18n().code(self.lang)
    }

    /// A language by its exact code (any case): one of [`LANGUAGES`] whose catalogs are embedded.
    pub fn from_code(code: &str) -> Option<Lang> {
        let info = LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(code))?;
        I18N.from_code(info.code).map(|lang| Lang { lang, catalogs: None })
    }

    /// Resolve the `language` preference: a language code, or [`AUTO`] (and anything unknown,
    /// e.g. a code from a newer version) to follow the system locale.
    pub fn from_pref(pref: &str) -> Lang {
        Lang::from_code(pref).unwrap_or_else(system_lang)
    }

    /// Every language the interface can be shown in: [`LANGUAGES`] in order, those whose catalogs
    /// are embedded (English alone in a build without craft-i18n).
    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().filter_map(|l| Lang::from_code(l.code))
    }

    /// Every registered language in the order a picker lists them: English first (the source
    /// language and the fallback), then the rest by their own name with accents folded, so
    /// Čeština sits under C rather than after Z. Names in other scripts follow the Latin ones in
    /// code point order: Greek, Cyrillic, Hebrew, Arabic, then the CJK languages.
    pub fn for_picker() -> Vec<Lang> {
        Self::for_picker_by(Lang::name)
    }

    /// [`for_picker`](Self::for_picker), ordered by the names the picker actually shows.
    ///
    /// `shown` must return each language's displayed name. Pass [`Lang::picker_name`] to keep a
    /// Latin-script fallback with the other Latin names when a script's face is missing, rather
    /// than sorting it into a block of unrenderable labels.
    pub fn for_picker_by(mut shown: impl FnMut(Lang) -> &'static str) -> Vec<Lang> {
        let mut rest: Vec<Lang> = Lang::all().filter(|l| l.code() != Lang::EN.code()).collect();
        rest.sort_by_cached_key(|l| name_sort_key(shown(*l)));
        std::iter::once(Lang::EN).chain(rest).collect()
    }

    /// The language's name in itself (its `@id language.name` row), shown in the Preferences
    /// dropdown.
    pub fn name(self) -> &'static str {
        self.i18n().name(self.lang)
    }

    /// The language's name in English, used by [`picker_name`](Self::picker_name) when this
    /// build's fonts cannot draw [`name`](Self::name).
    pub fn english_name(self) -> &'static str {
        english_name_for_code(self.code())
    }

    /// The name to show in the language picker: the native name when the current fonts can draw
    /// it, otherwise the English name. With egui 0.37's default `MissingGlyphPolicy::Panic`, a
    /// native name whose script has no face (for example Hindi in a build without a Devanagari
    /// face and with installed fonts turned off) would otherwise abort while the list opens.
    pub fn picker_name(self, drawable: impl FnOnce(&str) -> bool) -> &'static str {
        if drawable(self.name()) { self.name() } else { self.english_name() }
    }

    /// Whether the language is written right to left. Lookups stay logical; the egui fork
    /// shapes and reorders each run for display (see [`LangInfo::rtl`]).
    pub fn rtl(self) -> bool {
        self.info().is_some_and(|l| l.rtl)
    }

    /// Whether PdfCraft's own catalog (`pdfcraft.tsv`, not the shared `common.tsv`) has the row
    /// (`context`, `source`). The shared catalog's `@id` rows are keyed by the other apps' command
    /// ids, which can name another command (in Bulgarian and Indonesian its `file.close` row holds
    /// an id rather than a label), so command-id lookups ask this; every `@id` row PdfCraft had is
    /// in its own catalog. A test fixture has no shared catalog: its rows are its own.
    fn has_own(self, context: &str, source: &str) -> bool {
        if let Some(fixture) = self.catalogs {
            return fixture.get(self.lang, context, source).is_some();
        }
        let code = self.code();
        let Some(slot) = LANGUAGES.iter().position(|l| l.code == code).and_then(|i| OWN_ROWS.get(i)) else { return false };
        let rows: &HashSet<(&str, &str)> = slot.get_or_init(|| {
            let app = CRAFT_I18N.iter().find(|(c, ..)| c.eq_ignore_ascii_case(code)).map_or("", |(_, _, app)| *app);
            app.lines()
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| {
                    let mut columns = l.split('\t');
                    Some((columns.next()?, columns.next()?))
                })
                .collect()
        });
        let escape = |s: &str| s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t");
        rows.contains(&(escape(context).as_str(), escape(source).as_str()))
    }

    /// The embedded catalog texts this language reads, the shared one then PdfCraft's; none for
    /// English. For checks that the interface fonts draw every translation.
    pub fn catalog_texts(self) -> impl Iterator<Item = &'static str> {
        let code = self.code();
        CRAFT_I18N.iter().filter(move |(c, ..)| c.eq_ignore_ascii_case(code)).flat_map(|(_, shared, app)| [*shared, *app])
    }
}

/// Whether this build embeds the craft-i18n catalogs (`CRAFT_I18N_DIR` was set). Without them the
/// interface is English only; tests that need a translation skip with a note.
pub fn catalogs_embedded() -> bool {
    !CRAFT_I18N.is_empty()
}

/// The canonical `language` preference for user input: [`AUTO`] or a registered code (any case).
/// `None` for anything else, so callers can keep the current setting.
pub fn normalize_pref(pref: &str) -> Option<&'static str> {
    if pref.eq_ignore_ascii_case(AUTO) {
        return Some(AUTO);
    }
    Lang::from_code(pref).map(Lang::code)
}

/// Candidate language codes for a locale tag, most specific first: `zh_TW.UTF-8` →
/// `zh-tw`, `zh-hant`, `zh`.
fn candidates(tag: &str) -> Vec<String> {
    let base = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let parts: Vec<&str> = base.split('-').filter(|p| !p.is_empty()).collect();
    let Some(&primary) = parts.first() else { return Vec::new() };
    let mut out = Vec::new();
    for n in (1..=parts.len()).rev() {
        out.push(parts.get(..n).unwrap_or_default().join("-"));
    }
    if primary == "zh" && !parts.iter().any(|p| matches!(*p, "hans" | "hant")) {
        // Chinese by region when no script is given.
        let script = if parts.iter().any(|p| matches!(*p, "tw" | "hk" | "mo")) { "zh-hant" } else { "zh-hans" };
        out.insert(out.len().saturating_sub(1), script.to_string());
    }
    if primary == "pt" && !out.iter().any(|c| c == "pt-br") {
        // The only Portuguese catalog is Brazilian; other regions use it rather than English.
        out.insert(out.len().saturating_sub(1), "pt-br".to_string());
    }
    if matches!(primary, "no" | "nn") {
        // The only Norwegian catalog is Bokmål. `no` (Norwegian in general) and Nynorsk readers use
        // it rather than English; last, so a catalog of their own would win.
        out.push("nb".to_string());
    }
    out
}

/// The registered language for a locale tag such as `ja_JP.UTF-8`, `ja-JP`; `None` if the
/// language isn't supported. `C`/`POSIX` mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    let cands = candidates(tag);
    if matches!(cands.first().map(String::as_str), Some("c" | "posix")) {
        return Some(Lang::EN);
    }
    cands.iter().find_map(|c| Lang::from_code(c))
}

/// The system language (cached). English when it can't be determined.
pub fn system_lang() -> Lang {
    // Tests drive the UI by its English labels whatever the developer's locale is. This covers
    // the unit tests; the integration tests link the library as it ships, where `cfg!(test)` is
    // off, so each of their harnesses pins the `language` option to `en` instead.
    if cfg!(test) {
        return Lang::EN;
    }
    static SYSTEM: OnceLock<Lang> = OnceLock::new();
    *SYSTEM.get_or_init(detect_system_lang)
}

#[cfg(not(target_arch = "wasm32"))]
fn detect_system_lang() -> Lang {
    if let Some(l) = env_lang(|var| std::env::var(var).ok()) {
        return l;
    }
    // Apps started from the Finder don't inherit LANG: use the macOS preferred-languages list.
    // The absolute path keeps a `defaults` earlier on PATH from running; any failure means English.
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLanguages"]).output()
        && out.status.success()
        && let Some(l) = first_supported(&String::from_utf8_lossy(&out.stdout))
    {
        return l;
    }
    #[cfg(target_os = "windows")]
    if let Some(l) = windows_ui_language().as_deref().and_then(first_supported) {
        return l;
    }
    Lang::EN
}

/// The language the locale variables name, `LC_ALL` first, then `LC_MESSAGES`, then `LANG`;
/// `var` reads one.
#[cfg(not(target_arch = "wasm32"))]
fn env_lang(var: impl Fn(&str) -> Option<String>) -> Option<Lang> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|name| var(name).and_then(|v| language_override(&v)))
}

/// A named locale can override the display language. On Windows, the neutral
/// C/POSIX locale inherited from a launcher says nothing about the user's UI language.
#[cfg(not(target_arch = "wasm32"))]
fn language_override(tag: &str) -> Option<Lang> {
    let tag = tag.trim();
    if cfg!(target_os = "windows") && matches!(candidates(tag).first().map(String::as_str), Some("c" | "posix")) {
        return None;
    }
    lang_from_tag(tag)
}

/// The Windows display languages in preference order, one tag per line, queried once when Auto
/// first resolves. `sys-locale` asks Windows directly (`GetUserPreferredUILanguages`), so no
/// process is started.
#[cfg(target_os = "windows")]
fn windows_ui_language() -> Option<String> {
    let tags: Vec<String> = sys_locale::get_locales().collect();
    (!tags.is_empty()).then(|| tags.join("\n"))
}

/// The first supported language in a macOS `defaults read` list or Windows UI-culture output.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn first_supported(list: &str) -> Option<Lang> {
    list.split(['(', ')', ',', '"', '\n']).map(str::trim).filter(|s| !s.is_empty()).find_map(lang_from_tag)
}

/// The first supported language among BCP 47 tags in preference order, as the browser lists them
/// in `navigator.languages` (#2954). Only the first few tags are looked at: the list is short in
/// practice, and a page can't make Auto walk an unbounded one.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn first_supported_tag<S: AsRef<str>>(tags: impl IntoIterator<Item = S>) -> Option<Lang> {
    tags.into_iter().take(32).find_map(|tag| lang_from_tag(tag.as_ref().trim()))
}

/// The browser's preferred languages, as the desktop builds use the system's: `navigator.languages`
/// in order, then `navigator.language` (kept within the 32 tags `first_supported_tag` reads).
/// English when the browser offers none we have a catalog for.
#[cfg(target_arch = "wasm32")]
fn detect_system_lang() -> Lang {
    let Some(navigator) = web_sys::window().map(|w| w.navigator()) else { return Lang::EN };
    let mut tags: Vec<String> = navigator.languages().iter().take(31).filter_map(|v| v.as_string()).collect();
    tags.extend(navigator.language());
    first_supported_tag(&tags).unwrap_or(Lang::EN)
}

thread_local! {
    // Per thread, as in PhotoCraft: independent app and test threads (kittest harnesses run in
    // parallel) must not change each other's drawing language.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::EN) };
}

/// Set the UI language for drawing (the shell calls this once per frame from the preference), so
/// widgets can translate without every call site carrying a language around.
pub fn set_current(lang: Lang) {
    CURRENT.set(lang);
}

/// The language the UI is drawn in.
/// `label` as it reads inside a sentence ("add a text box"): lowercased, except in languages
/// that capitalise nouns (German), where lowercasing would misspell it.
pub fn in_sentence(label: &str) -> std::borrow::Cow<'_, str> {
    match current().code() {
        "de" => std::borrow::Cow::Borrowed(label),
        "tr" => std::borrow::Cow::Owned(label.chars().flat_map(lower_turkish).collect()),
        _ => std::borrow::Cow::Owned(label.to_lowercase()),
    }
}

/// The translation of `english` in upper case, for section titles. Rust's case mapping knows no
/// language, and Turkish has a dotted and a dotless i (`i` ↔ `İ`, `ı` ↔ `I`): "Gelişmiş" must
/// become "GELİŞMİŞ", not "GELIŞMIŞ". A label without a Turkish row is still English and keeps
/// the English rule.
pub fn upper_label(english: &str) -> String {
    let lang = current();
    let shown = tr(lang, english);
    if lang.code() == "tr" && has(lang, english) { shown.chars().flat_map(upper_turkish).collect() } else { shown.to_uppercase() }
}

fn upper_turkish(c: char) -> std::char::ToUppercase {
    match c {
        'i' => 'İ'.to_uppercase(),
        'ı' => 'I'.to_uppercase(),
        c => c.to_uppercase(),
    }
}

fn lower_turkish(c: char) -> std::char::ToLowercase {
    match c {
        // `İ`.to_lowercase() is "i" plus a combining dot above.
        'İ' => 'i'.to_lowercase(),
        'I' => 'ı'.to_lowercase(),
        c => c.to_lowercase(),
    }
}

pub fn current() -> Lang {
    CURRENT.get()
}

/// Does `lang` have a catalog entry for this plain string? (English never does: it is the source.)
pub fn has(lang: Lang, s: &str) -> bool {
    lang.i18n().get(lang.lang, "", s).is_some()
}

/// Translate an English UI string into the current language ([`tr`] with [`current`]).
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// The name of a keyboard key, distinct from a command such as Delete. Missing key-name
/// translations use the English key name, never a plain command translation.
pub fn key_name(s: &str) -> &str {
    let lang = current();
    lang.i18n().get(lang.lang, "key", s).unwrap_or(s)
}


/// Raff's own strings (library home, About) in Arabic: not in craft-i18n, so they
/// live here. RAFF the logo stays English.
fn raff_ar(s: &str) -> Option<&'static str> {
    Some(match s {
        "My Library" => "مكتبتي", "Favorites" => "المفضلة", "Import Books" => "استيراد الكتب", "Added {n} book(s) to your library" => "اتضاف {n} كتاب لمكتبتك",
        // Reworded for Raff, so craft-i18n's PdfCraft-keyed row no longer matches.
        "This field's font can't draw “{c}” ({code}), so Raff shows ? in its place. The value is saved, and other PDF viewers redraw the field from it." =>
            "خط هذا الحقل لا يستطيع رسم «{c}» ({code})، لذا يعرض رَفّ علامة ? مكانه. القيمة محفوظة، وتعيد برامج عرض PDF الأخرى رسم الحقل منها.",
        "All books" => "كل الكتب", "All Books" => "كل الكتب", "Continue reading" => "متابعة القراءة",
        "Recently added" => "أضيف مؤخراً", "Recently read" => "قُرئ مؤخراً", "Tools" => "الأدوات",
        "Settings" => "الإعدادات", "MAIN" => "الرئيسية", "SETTINGS" => "الإعدادات",
        "Back to Library" => "العودة إلى المكتبة", "Library Folder" => "مجلد المكتبة",
        "General and Interface" => "عام والواجهة", "Appearance" => "المظهر",
        "Documents and View" => "المستندات والعرض", "Comments" => "التعليقات",
        "Fill and Sign" => "التعبئة والتوقيع", "AI Integrations" => "تكاملات الذكاء الاصطناعي",
        "About" => "حول", "Check for updates" => "التحقق من التحديثات", "Checking for updates\u{2026}" => "جارٍ التحقق من التحديثات…", "Raff is up to date" => "رَفّ محدّث", "You already have the latest version." => "عندك أحدث نسخة بالفعل.", "Update available: Raff" => "تحديث متاح: رَفّ", "What's new" => "ما الجديد", "Download" => "تنزيل وتثبيت", "Downloading and installing update\u{2026}" => "جارٍ تنزيل التحديث وتثبيته…", "Raff will restart when it is done." => "سيعيد رَفّ التشغيل عند الانتهاء.", "Update failed" => "فشل التحديث", "The update could not be downloaded or installed. Try again later." => "تعذر تنزيل التحديث أو تثبيته. حاول لاحقاً.", "Cancel" => "إلغاء", "See the release page for details." => "شوف صفحة الإصدار للتفاصيل.", "Update Now" => "حدّث الآن", "Later" => "لاحقاً", "Got it" => "تمام", "Open GitHub" => "فتح GitHub", "Open Portfolio" => "فتح البورتفوليو", "About Raff" => "حول رَفّ", "Report a problem" => "الإبلاغ عن مشكلة", "Version copied \u{2014} paste it into the form" => "تم نسخ الإصدار — الصقه في النموذج", "Welcome to Raff" => "مرحباً بك في رَفّ",
        "Your Books. Your Space." => "كتبك. مساحتك.",
        "Raff is your personal ebook library and PDF/EPUB reader. Choose one folder of books and Raff reads your library from it; your files stay where they are." => "رَفّ مكتبتك الشخصية وقارئ كتب PDF وEPUB. اختر مجلداً واحداً للكتب ويقرأ رَفّ مكتبتك منه وتبقى ملفاتك في مكانها.",
        "A cover library with tags, favorites, reading status and progress" => "مكتبة بالأغلفة مع وسوم ومفضلة وحالة قراءة وتقدم",
        "Continue Reading and Recently Read, resuming where you left off" => "متابعة القراءة وقُرئ مؤخراً، وتكمل من حيث توقفت",
        "Highlights and notes you can export to Markdown" => "تمييز وملاحظات تقدر تصدّرها إلى Markdown",
        "Every PDF tool in one place: edit, convert, sign, organize and more" => "كل أدوات PDF في مكان واحد: تحرير وتحويل وتوقيع وتنظيم وأكثر",
        "Arabic and English, light and dark, fully offline and private" => "عربي وإنجليزي، فاتح وداكن، دون اتصال وبخصوصية كاملة",
        "By Sayed Elghanam." => "بواسطة سيد الغنام.",
        "Get started" => "ابدأ", "Your library folder" => "مجلد مكتبتك",
        "Choose library folder" => "اختر مجلد المكتبة", "Choose your books folder" => "اختر مجلد كتبك",
        "Current folder" => "المجلد الحالي", "Change folder" => "تغيير المجلد",
        "Search whole device" => "البحث في الجهاز كله", "No folder chosen yet" => "لم يُختر مجلد بعد",
        "Search books, authors…" => "ابحث عن الكتب والمؤلفين…", "Filter" => "تصفية", "Sort" => "ترتيب",
        "All" => "الكل", "All tags" => "كل الوسوم", "Title" => "العنوان", "Author" => "المؤلف",
        "Pages" => "الصفحات", "pages" => "صفحة", "Page" => "صفحة", "of" => "من",
        "Grid" => "شبكة", "List" => "قائمة", "Tags" => "الوسوم", "+ Tags" => "+ وسوم",
        "Add tag" => "إضافة وسم", "New tag\u{2026}" => "وسم جديد…",
        "Choose existing tags, or create a new one." => "اختر وسوماً موجودة أو أنشئ وسماً جديداً.",
        "No tags yet. Create the first one below." => "لا وسوم بعد. أنشئ أول وسم بالأسفل.",
        "Set status" => "تعيين الحالة", "No status" => "بدون حالة", "Reading" => "أقرأه",
        "Finished" => "أنهيته", "Up next" => "التالي", "Continue" => "متابعة",
        "CONTINUE READING" => "متابعة القراءة", "Last page" => "آخر صفحة",
        "0% · Not started yet" => "0% · لم يبدأ بعد", "Recent" => "الأخيرة",
        "Add to Favorites" => "إضافة إلى المفضلة", "Remove from Favorites" => "إزالة من المفضلة",
        "Favorite" => "مفضل", "Favorited" => "في المفضلة",
        "Collapse sidebar" => "طي الشريط الجانبي", "Show sidebar" => "إظهار الشريط الجانبي",
        "Raff by Sayed Elghanam" => "رَفّ بواسطة سيد الغنام",
        "Scanning your books…" => "جارٍ فحص كتبك…",
        "Searching this device for books…" => "جارٍ البحث عن الكتب في هذا الجهاز…",
        "Found on this device" => "وُجد على هذا الجهاز", "Close" => "إغلاق", "Open" => "فتح",
        "Open file" => "فتح ملف", "Pinned Tools" => "الأدوات المثبتة", "Unpin" => "إلغاء التثبيت",
        "Pin a tool…" => "تثبيت أداة…", "Pin a folder…" => "تثبيت مجلد…",
        "Every PDF tool, one place. The library stays the home." => "كل أدوات PDF في مكان واحد. المكتبة هي البيت.",
        "No books match. Add PDF or EPUB files to the folder, or clear the filters." => "لا كتب مطابقة. أضف ملفات PDF أو EPUB إلى المجلد أو امسح عوامل التصفية.",
        "Choose the one folder that holds your books. Raff reads your library from it; your files stay where they are." => "اختر المجلد الواحد الذي يضم كتبك. يقرأ رَفّ مكتبتك منه وتبقى ملفاتك في مكانها.",
        "Your books, your space. Choose the folder that holds your books and Raff reads your library from it; your files stay where they are." => "كتبك، مساحتك. اختر المجلد الذي يضم كتبك ويقرأ رَفّ مكتبتك منه وتبقى ملفاتك في مكانها.",
        "Contributors" => "المساهمون", "Privacy" => "الخصوصية", "Copy version info" => "نسخ معلومات الإصدار",
        "Raff works offline. No telemetry, no account, and no cloud processing unless you add a provider." => "يعمل رَفّ دون اتصال. لا تتبع ولا حساب ولا معالجة سحابية ما لم تضف مزوداً.",

        // Settings, every tab (Sayed, 28 Dec 2026): anything craft-i18n leaves English.
        "Theme & Surface" => "الثيم والسطح", "Appearance Mode" => "وضع المظهر",
        "Motion" => "الحركة", "Dark Active" => "الداكن مفعّل", "Light Active" => "الفاتح مفعّل",
        "Light" => "فاتح", "Dark" => "داكن", "System" => "النظام",
        "Sync with system" => "مزامنة مع النظام", "Full" => "كاملة", "Reduced" => "مخفّضة",
        "Library folder" => "مجلد المكتبة", "General & Interface" => "عام والواجهة",
        "Documents and view" => "المستندات والعرض", "Comment" => "التعليقات",
        "Fill & Sign" => "التعبئة والتوقيع", "Digital signature (certificate)" => "توقيع رقمي بشهادة", "Reset Section" => "إعادة تعيين القسم",
        "Auto" => "تلقائي", "Auto ({percent}%)" => "تلقائي ({percent}%)",
        "Interface language" => "لغة الواجهة", "Interface size" => "حجم الواجهة",
        "Auto follows the system's text size. Pages always render at the display's full resolution." => "يتبع التلقائي حجم نص النظام. تُعرض الصفحات دائماً بدقة الشاشة الكاملة.",
        "Tools panel side" => "جانب لوحة الأدوات", "Navigation rail side" => "جانب شريط التنقل",
        "Page navigation controls" => "عناصر التنقل بين الصفحات", "Animation effects" => "تأثيرات الحركة",
        "Left" => "يسار", "Right" => "يمين", "In the rail" => "في الشريط الجانبي",
        "In a bar at the top" => "في شريط بالأعلى", "Use system setting" => "استخدام إعداد النظام",
        "On" => "مفعّلة", "Off" => "معطّلة",
        "Reopen the files that were open when Raff last closed" => "إعادة فتح الملفات التي كانت مفتوحة عند إغلاق رَفّ آخر مرة",
        "Restore the last view (page, zoom and page display) when a document is opened again" => "استعادة آخر عرض (الصفحة والتكبير وعرض الصفحات) عند فتح المستند مرة أخرى",
        "Reload documents when their files change on disk" => "إعادة تحميل المستندات عند تغيّر ملفاتها على القرص",
        "Show a notice when a document is secured" => "إظهار إشعار عند تأمين مستند",
        "Show validation marks over signed signatures" => "إظهار علامات التحقق فوق التوقيعات الموقّعة",
        "Recent files to keep" => "الملفات الأخيرة المحفوظة",
        "Lowering this forgets the oldest files. At 0 there is no list." => "تقليل هذا العدد ينسى أقدم الملفات. عند 0 لا توجد قائمة.",
        "Use system title bar" => "استخدام شريط عنوان النظام",
        "Show a basic title bar for the window buttons instead of the tab strip." => "إظهار شريط عنوان بسيط لأزرار النافذة بدلاً من شريط التبويبات.",
        "Show a basic title bar for the window buttons instead of the tab strip. GNOME doesn't draw title bars for apps, so this one doesn't follow its theme." => "إظهار شريط عنوان بسيط لأزرار النافذة بدلاً من شريط التبويبات. لا يرسم GNOME أشرطة عنوان للتطبيقات، لذا لا يتبع هذا الشريط ثيمه.",
        "Reading colours" => "ألوان القراءة", "Text" => "النص", "Page background" => "خلفية الصفحة",
        "Only change the colour of black text or line art" => "تغيير لون النص الأسود أو الخطوط فقط",
        "Change the colour of line art as well as text" => "تغيير لون الخطوط أيضاً إلى جانب النص",
        "Show Page Edge Shadows" => "إظهار ظلال حواف الصفحة", "Highlight fields" => "تمييز الحقول",
        "Custom" => "مخصص", "Black on white" => "أسود على أبيض", "White on black" => "أبيض على أسود",
        "Yellow on black" => "أصفر على أسود", "Green on black" => "أخضر على أسود",
        "Colours are remapped while rendering; the document itself never changes." => "تُعاد خريطة الألوان أثناء العرض؛ المستند نفسه لا يتغير أبداً.",
        "Default workspace mode" => "وضع مساحة العمل الافتراضي",
        "Used when opening PDFs. An explicit launch or control mode takes precedence for the session." => "يُستخدم عند فتح ملفات PDF. وضع التشغيل أو التحكم الصريح له الأولوية في الجلسة.",
        "Show form field reminder" => "إظهار تذكير حقول النموذج",
        "Default page display" => "عرض الصفحات الافتراضي", "Single page" => "صفحة واحدة",
        "Two-page view" => "عرض صفحتين", "Continuous scrolling" => "التمرير المستمر",
        "Show gaps between pages" => "إظهار فجوات بين الصفحات",
        "Hide gaps to join page edges. Margins inside the PDF remain unchanged." => "إخفاء الفجوات لوصل حواف الصفحات. تبقى الهوامش داخل PDF كما هي.",
        "Full screen fills the screen with one page at a time" => "ملء الشاشة يعرض صفحة واحدة في كل مرة",
        "Turn off to keep the page display, such as continuous scrolling, in full screen." => "عطّله للحفاظ على عرض الصفحات، مثل التمرير المستمر، في ملء الشاشة.",
        "Esc leaves full screen" => "Esc يخرج من ملء الشاشة",
        "Turn off so that only Ctrl+L (⌘L on macOS) leaves full screen, as for a kiosk display." => "عطّله ليخرج Ctrl+L فقط (⌘L على macOS) من ملء الشاشة، كما في شاشات الأكشاك.",
        "Default zoom" => "التكبير الافتراضي", "Fit to width" => "ملاءمة العرض",
        "Zoom to page level" => "تكبير لمستوى الصفحة",
        "Used when a PDF doesn't ask for a layout or zoom. Continuous scrolling never snaps between pages." => "يُستخدم عندما لا يطلب PDF تخطيطاً أو تكبيراً. التمرير المستمر لا يقفز بين الصفحات أبداً.",
        "Custom zoom (%)" => "تكبير مخصص (%)",
        "Always use my default zoom and page layout" => "استخدم دائماً التكبير وتخطيط الصفحات الافتراضيين",
        "Open web and email addresses written in the page text" => "فتح عناوين الويب والبريد المكتوبة في نص الصفحة",
        "Only web (http, https) and email addresses open, and Raff asks first, as for other links." => "تُفتح عناوين الويب (http وhttps) والبريد فقط، ويسأل رَفّ أولاً كما مع الروابط الأخرى.",
        "Footer excluded from text selection (% of page height)" => "التذييل المستبعد من تحديد النص (% من ارتفاع الصفحة)",
        "Skip text in the bottom part of each page when selecting and copying. Set to 0 to include the whole page." => "تخطَّ النص في الجزء السفلي من كل صفحة عند التحديد والنسخ. عيّنه 0 لشمل الصفحة كلها.",
        "Units" => "الوحدات", "For page sizes and margins." => "لأحجام الصفحات والهوامش.",
        "Show art, trim and bleed boxes" => "إظهار صناديق العمل والقص والهوامش",
        "Box edge marks: bleed has one tick, trim has two, and art has three." => "علامات حواف الصناديق: الهامش له علامة واحدة، والقص علامتان، والعمل ثلاث.",
        "Scroll speed (mouse wheel and arrow keys)" => "سرعة التمرير (عجلة الفأرة ومفاتيح الأسهم)",
        "Slow" => "بطيئة", "Normal" => "عادية", "Fast" => "سريعة",
        "Invert middle-button drag" => "عكس سحب الزر الأوسط",
        "Panning or auto-scrolling with the middle (wheel) button moves the page the other way." => "التحريك أو التمرير التلقائي بالزر الأوسط (العجلة) يحرّك الصفحة في الاتجاه الآخر.",
        "Name on new comments" => "الاسم على التعليقات الجديدة",
        "Hide hover previews for highlights without comment text" => "إخفاء معاينات التمرير للتمييزات بلا نص تعليق",
        "Flatten Fill & Sign when saving" => "تسطيح التعبئة والتوقيع عند الحفظ",
        "Text, marks and signatures become part of the page. Other comments stay editable." => "يصبح النص والعلامات والتوقيعات جزءاً من الصفحة. تبقى التعليقات الأخرى قابلة للتحرير.",
        "Otherwise, ask on the first save after a signature is placed" => "وإلا، اسأل عند أول حفظ بعد وضع توقيع",
        "Fill & Sign dates" => "تواريخ التعبئة والتوقيع", "Pattern" => "النمط",
        "Date format" => "تنسيق التاريخ", "Language" => "اللغة",
        "Same as interface ({language})" => "مثل الواجهة ({language})",
        "Today: {date}" => "اليوم: {date}",
        "yyyy or yy year · m or mm month · mmm or mmmm month name · d or dd day · ddd or dddd weekday. H, h, M, s and t are time letters and can't be used on their own: put {escape} before a letter to show it as is." => "yyyy أو yy للسنة · m أو mm للشهر · mmm أو mmmm لاسم الشهر · d أو dd لليوم · ddd أو dddd ليوم الأسبوع. H وh وM وs وt حروف وقت ولا تُستخدم وحدها: ضع {escape} قبل الحرف لإظهاره كما هو.",
        "{chars} can't be written into the PDF yet: Fill & Sign text is Western European only. Pick a numeric format such as dd.mm.yyyy." => "لا يمكن كتابة {chars} في PDF بعد: نص التعبئة والتوقيع بأوروبا الغربية فقط. اختر تنسيقاً رقمياً مثل dd.mm.yyyy.",
        "Use JavaScript" => "استخدام JavaScript",
        "Scripts run in a sandbox without file or network access. A script that asks to open a web page needs your permission first. With JavaScript off, Acrobat's standard format, validate and calculate functions still work." => "تعمل البرامج النصية في بيئة معزولة بلا وصول للملفات أو الشبكة. البرنامج الذي يطلب فتح صفحة ويب يحتاج إذنك أولاً. مع إيقاف JavaScript تبقى دوال Acrobat القياسية للتنسيق والتحقق والحساب تعمل.",
        "Let AI agents use this window" => "السماح لوكلاء الذكاء الاصطناعي باستخدام هذه النافذة",
        "Agents reach the open window through pdfcraft-cli mcp, on the Control Port (0: any free port)." => "يصل الوكلاء إلى النافذة المفتوحة عبر pdfcraft-cli mcp، على منفذ التحكم (0: أي منفذ حر).",
        "Allow Agent Control" => "السماح بتحكم الوكلاء", "Control Port" => "منفذ التحكم",
        "Folder agents can open from" => "المجلد الذي يفتح منه الوكلاء",
        "Folder agents can save to" => "المجلد الذي يحفظ فيه الوكلاء",
        "Browse..." => "استعراض...", "None" => "لا شيء", "When Raff is closed" => "عند إغلاق رَفّ",
        "Open Raff" => "فتح رَفّ", "Work without a window" => "العمل بلا نافذة",
        "Ask to open Raff" => "السؤال عن فتح رَفّ",
        "All tools" => "كل الأدوات", "Read" => "قراءة", "Edit" => "تحرير",
        "Convert" => "تحويل", "E-Sign" => "التوقيع الإلكتروني",

        "Raff is a personal ebook library and PDF reader/editor for Linux: one folder of books as a cover grid, with tags, favorites, reading status and progress that resumes where you left off." => "رَفّ مكتبة كتب شخصية وقارئ ومحرر PDF للينكس: مجلد واحد من الكتب في شبكة أغلفة، مع وسوم ومفضلة وحالة قراءة وتقدم يستأنف من حيث توقفت.",
        "Added in Raff: the library home (Continue Reading, Recently Added, Favorites), book tags and status, highlights and notes with Markdown export, and the Raff design system." => "المضاف في رَفّ: الرئيسية (متابعة القراءة، أضيف مؤخراً، المفضلة)، وسوم الكتب وحالتها، التمييزات والملاحظات مع تصدير Markdown، ونظام تصميم رَفّ.",
        "By Sayed Elghanam." => "بواسطة سيد الغنام.",
        "Raff is a fork of PdfCraft; the original PdfCraft contributors are credited in the Contributors tab." => "رَفّ فرع من PdfCraft؛ مساهمو PdfCraft الأصليون مذكورون في تبويب المساهمين.",
        "Contents" => "المحتويات", "Highlights & Notes" => "التمييزات والملاحظات",
        "Chapter" => "الفصل", "Previous chapter" => "الفصل السابق", "Next chapter" => "الفصل التالي",
        "Export to PDF" => "تصدير إلى PDF", "Export to Word" => "تصدير إلى Word",
        "Export to Presentation" => "تصدير إلى عرض تقديمي", "Export to Image" => "تصدير إلى صورة",
        "Export embedded images" => "تصدير الصور المدمجة في الملف",
        "Export embedded images…" => "تصدير الصور المدمجة في الملف…",
        "Only the pictures embedded inside the PDF are exported, each once, named after the document and page. Text pages have no embedded pictures. To save the pages themselves as images, use Extract pages as images. JPEG images are saved unchanged; others as PNG." => "تُصدَّر فقط الصور المدمجة داخل ملف PDF، كل صورة مرة واحدة، باسم المستند ورقم الصفحة. الصفحات النصية ليست فيها صور مدمجة. لحفظ الصفحات نفسها كصور، استخدم استخراج الصفحات كصور. تُحفظ صور JPEG كما هي، وغيرها بصيغة PNG.",
        "No embedded images in these pages. To save the pages themselves as images, use Extract pages as images." => "لا توجد صور مدمجة في هذه الصفحات. لحفظ الصفحات نفسها كصور، استخدم استخراج الصفحات كصور.",
        "Extract pages as images" => "استخراج الصفحات كصور",
        "Extract pages as images…" => "استخراج الصفحات كصور…",
        "One {f} file per extracted page, named after the document and page." => "ملف {f} لكل صفحة مستخرجة، باسم المستند ورقم الصفحة.", "Export to HTML" => "تصدير إلى HTML",
        "Export to RTF" => "تصدير إلى RTF", "Export to Text" => "تصدير إلى نص",
        "Export to EPUB…" => "تصدير إلى EPUB…", "EPUB ebook" => "كتاب EPUB",
        "This book has no images to export" => "لا صور في هذا الكتاب لتصديرها",
        "No pages could be drawn as images" => "تعذر رسم أي صفحة كصورة",
        "Couldn't convert: {e}" => "تعذر التحويل: {e}",
        "Search in book" => "البحث في الكتاب", "Export notes" => "تصدير الملاحظات",
        "Copy all notes" => "نسخ كل الملاحظات", "Home" => "الرئيسية",
        "Spreadsheet (.xlsx)" => "جدول بيانات (.xlsx)",
        "Make accessible" => "جعله قابلاً للوصول",
        "Automatically tag the document, then check it and add alternate text where figures need it." => "وسم المستند تلقائياً، ثم فحصه وإضافة نص بديل حيث تحتاجه الصور.",
        "Fix reading order" => "إصلاح ترتيب القراءة",
        "Console" => "وحدة التحكم",
        "1 figure needs alternate text." => "صورة واحدة تحتاج نصاً بديلاً.",
        "{n} figures need alternate text." => "{n} صورة تحتاج نصاً بديلاً.",
        // Local reading features (2 Jan 2027): dictionary, voices, statistics,
        // search in all books, CBZ/MOBI/TXT.
        "Search in all books" => "البحث في كل الكتب",
        "Reading statistics" => "إحصائيات القراءة",
        "Kept only on this device, in your library file. Nothing is sent anywhere." => "محفوظة على هذا الجهاز فقط، في ملف مكتبتك. لا يُرسل شيء إلى أي مكان.",
        "Today" => "اليوم", "Pages today" => "صفحات اليوم", "Day streak" => "أيام متتالية",
        "Total reading time" => "إجمالي وقت القراءة", "Total pages" => "إجمالي الصفحات",
        "Sessions" => "جلسات", "Books in library" => "كتب في المكتبة",
        "Last 7 days" => "آخر 7 أيام", "Most read" => "الأكثر قراءة",
        "Open a book and read a little; your time and pages will show here." => "افتح كتاباً واقرأ قليلاً؛ سيظهر وقتك وصفحاتك هنا.",
        "Searches the full text of every book in your library, on this device." => "يبحث في النص الكامل لكل كتاب في مكتبتك، على هذا الجهاز. عدد الكتب:",
        "Search inside all books…" => "ابحث داخل كل الكتب…", "Search" => "بحث",
        "Searching inside your books…" => "جارٍ البحث داخل كتبك…",
        "Type a word or phrase and press Search." => "اكتب كلمة أو عبارة واضغط بحث.",
        "results for" => "نتيجة عن",
        "No book in your library contains that text." => "لا يوجد كتاب في مكتبتك يحتوي هذا النص.",
        "Dictionary" => "القاموس", "Listen" => "استمع",
        "Tap a word in the chapter, or type one:" => "اضغط كلمة في الفصل، أو اكتب واحدة:",
        "Word" => "كلمة", "Look up" => "ابحث", "words, offline" => "كلمة، دون اتصال",
        "Not in the offline dictionary" => "غير موجودة في القاموس المحلي",
        "Voice" => "الصوت", "Default voice" => "الصوت الافتراضي", "Speed" => "السرعة",
        "Listen to this chapter" => "استمع إلى هذا الفصل",
        "This comic is pictures only, so there is no text to read aloud." => "هذا الكوميك صور فقط، فلا يوجد نص لقراءته بصوت عالٍ.",
        "No system voice found. Install speech-dispatcher or espeak-ng to hear books read aloud." => "لم يُعثر على صوت في الجهاز. ثبّت speech-dispatcher أو espeak-ng لسماع الكتب بصوت عالٍ.",
        "Couldn't start reading aloud: {e}" => "تعذر بدء القراءة بصوت عالٍ: {e}",
        "Reading aloud…" => "جارٍ القراءة بصوت عالٍ…", "Stop" => "إيقاف",
        "chapters with matches" => "فصل فيه نتائج",
        "Previous page" => "الصفحة السابقة", "Next page" => "الصفحة التالية",
        _ => return None,
    })
}

/// Translate an English UI string; unknown strings come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    if lang.code() == "ar" { if let Some(ar) = raff_ar(s) { return ar; } }
    lang.i18n().t(lang.lang, s)
}

/// How the layers below say their own sentences in the current language.
///
/// The checker, the preflight profiles and the signature panel hand over a whole English wording
/// — holes and all — and the document's own words apart from it, so this is all they need of us:
/// `f.said(&i18n::words)` says the sentence here, and `in_english` says it in English. An unknown
/// wording comes back as it stands, which is the English, so a catalog that is missing one is a
/// sentence in English rather than a gap.
pub fn words(wording: &str) -> String {
    t(wording).to_owned()
}

/// Like [`tr`], for an English string that needs a disambiguating `context`.
pub fn tr_ctx<'a>(lang: Lang, context: &str, s: &'a str) -> &'a str {
    if lang.code() == "ar" { if let Some(ar) = raff_ar(s) { return ar; } }
    lang.i18n().tc(lang.lang, context, s)
}

/// A string keyed by its command id, falling back to the translation of the English `label`. Only
/// PdfCraft's own `@id` rows count ([`own_id`]).
pub fn tr_id<'a>(lang: Lang, id: &str, label: &'a str) -> &'a str {
    if own_id(lang, id, label) { lang.i18n().tid(lang.lang, id, label) } else { tr(lang, label) }
}

/// A platform service's message in the current language: its catalog id's row, else the translation of its English.
pub fn platform_text(text: craft::platform::PlatformText) -> String {
    let lang = current();
    lang.i18n().tid(lang.lang, text.key(), text.english).to_owned()
}

/// Whether `lang` has PdfCraft's own `@id` row for `id` ([`Lang::has_own`]: command ids are each
/// app's own) and it keeps the `{placeholders}` and trailing `…` of the English `label`. craft-i18n
/// can't check that, because an `@id` row's source is the id, so a row that doesn't is skipped
/// here and the label's translation shows instead.
fn own_id(lang: Lang, id: &str, label: &str) -> bool {
    lang.has_own("@id", id) && lang.i18n().get(lang.lang, "@id", id).is_some_and(|translated| same_shape(translated, label))
}

/// Whether `translated` has the `{placeholders}` (in any order) and the trailing `…` of `english`,
/// the check craft-i18n makes on every row whose source is English text, and no `{` left open or
/// `}` without its `{`.
fn same_shape(translated: &str, english: &str) -> bool {
    let placeholders = |text: &str| -> Option<Vec<String>> {
        let mut names = text.split('{').skip(1).map(|p| p.split_once('}').map(|(name, _)| name.to_owned())).collect::<Option<Vec<_>>>()?;
        if text.matches('}').count() != names.len() {
            return None;
        }
        names.sort_unstable();
        Some(names)
    };
    translated.ends_with('…') == english.ends_with('…') && placeholders(translated).is_some_and(|names| Some(names) == placeholders(english))
}

/// Fill `{name}` placeholders in one pass. Unknown placeholders are left as written, and inserted
/// values are never read as templates again. It adds no bidi isolates: the text path orders each
/// run for display.
pub use craft_i18n::fmt_plain as fmt;

/// A generated history label (the action part of "Undo …") in the current language. Captured
/// values (file and field names) are inserted as they are; unknown labels are looked up whole.
pub fn action_label(text: &str) -> String {
    for (prefix, template) in [
        ("Insert pages from ", "Insert pages from {name}"),
        ("Fill in ", "Fill in {name}"),
        ("Set the image of ", "Set the image of {name}"),
        ("Edit script of ", "Edit script of {name}"),
        ("Import ", "Import {name}"),
    ] {
        if let Some(value) = text.strip_prefix(prefix) {
            return fmt(t(template), &[("name", value)]);
        }
    }
    if let Some(key) = text.strip_prefix("Change ")
        && ["Title", "Author", "Subject", "Keywords", "Creator", "Producer"].contains(&key)
    {
        return fmt(t("Change {key}"), &[("key", t(key))]);
    }
    if let Some(n) = text.strip_prefix("Delete ").and_then(|rest| rest.strip_suffix(" fields")).and_then(|n| n.parse::<u64>().ok()) {
        return trn(current(), n, "Delete {n} field", "Delete {n} fields");
    }
    t(text).to_owned()
}

/// A history label in the current language, out of the engine's own two parts: the wording is
/// looked up whole and the document's own word goes into its `{}` afterwards, so a file or field
/// name is never read as part of the wording. This is exact where [`action_label`] has to guess
/// from the English text, and is what the engine's own labels go through.
pub fn edit_label(label: &pdfcraft_engine::Label) -> String {
    // A batch's wording is only the hole: it carries its name as text, which from below L7 is one
    // of `BATCH_LABELS` and so is looked up too.
    if let Some(name) = label.value.as_deref().filter(|_| label.wording == "{batch}") {
        return t(name).to_owned();
    }
    label.said(t(label.wording))
}

/// A command label such as "Undo Insert pages from a.pdf" in the current language. A catalog
/// whose word order doesn't put the verb first translates "Undo {action}" and "Redo {action}"
/// as whole phrases, both of them; otherwise the translated verb goes before the action. (The
/// shared catalog has "Undo {action}" without "Redo {action}" in some languages, where one phrase
/// alone would word Undo and Redo differently.)
pub fn command_label(text: &str) -> String {
    for (prefix, template) in [("Undo", "Undo {action}"), ("Redo", "Redo {action}")] {
        if let Some(action) = text.strip_prefix(prefix).and_then(|tail| tail.strip_prefix(' ')) {
            let action = action_label(action);
            if has(current(), "Undo {action}") && has(current(), "Redo {action}") {
                return fmt(t(template), &[("action", &action)]);
            }
            return format!("{} {action}", t(prefix));
        }
    }
    t(text).to_owned()
}

/// A registered command's menu label: its `@id` entry in PdfCraft's own catalog if there is one
/// that keeps the label's shape ([`own_id`]), otherwise [`command_label`] of the current English
/// label.
pub fn menu_label(id: &str, label: &str) -> String {
    let lang = current();
    match own_id(lang, id, label).then(|| lang.i18n().get(lang.lang, "@id", id)).flatten() {
        Some(translated) => translated.to_owned(),
        None => command_label(label),
    }
}

/// A plural-aware message: `one`/`other` are the English forms (with `{n}` where the count goes).
/// The form is the language's CLDR category; `{n}` is written in `0`–`9` without grouping or
/// isolate marks, as PdfCraft always has.
pub fn trn(lang: Lang, n: u64, one: &str, other: &str) -> String {
    if lang.code() == "ar" {
        match other {
            "{n} books" => return format!("{n} كتاب"),
            "{n} authors" => return format!("{n} مؤلف"),
            _ => {}
        }
    }
    lang.i18n().trn_plain(lang.lang, n, one, other)
}

/// `name` lowercased with the Latin accents that occur in language names folded away, so a
/// byte-wise sort reads alphabetically. Other scripts are left as they are.
fn name_sort_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ě' | 'ę' | 'ế' | 'ệ' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ő' => 'o',
            'ś' | 'š' => 's',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            c => c,
        })
        .collect()
}

/// A test language whose PdfCraft catalog is `source` (catalog format), so tests of lookup code
/// don't depend on the embedded catalogs' wording. `code` picks the CLDR plural rules.
#[cfg(test)]
pub(crate) fn fixture_lang(code: &'static str, source: &'static str) -> Lang {
    let embedded: &'static craft_i18n::Embedded = Box::leak(Box::new([(code, "", source)]));
    let (i18n, _) = I18n::new(embedded, &[code]);
    let i18n: &'static I18n = Box::leak(Box::new(i18n));
    let lang = i18n.from_code(code).unwrap_or(craft_i18n::Lang::EN);
    Lang { lang, catalogs: Some(i18n) }
}

/// For a test that needs the embedded catalogs: `false`, with a note, when none were embedded
/// (`CRAFT_I18N_DIR` unset), so the test can skip; the interface is then English only.
#[cfg(test)]
pub(crate) fn needs_catalogs() -> bool {
    if !catalogs_embedded() {
        eprintln!("skipped: built without craft-i18n (set CRAFT_I18N_DIR to a craft-i18n checkout); the interface is English only");
    }
    catalogs_embedded()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod picker_order_tests {
    use super::*;

    #[test]
    fn picker_lists_english_first_then_names_alphabetically() {
        let order = Lang::for_picker();
        assert_eq!(order.first().map(|l| l.code()), Some(Lang::EN.code()));
        assert_eq!(order.len(), Lang::all().count());
        let keys: Vec<String> = order[1..].iter().map(|l| name_sort_key(l.name())).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
        assert_eq!(name_sort_key("Čeština"), "cestina");
        assert_eq!(name_sort_key("Türkçe"), "turkce");
    }
}
