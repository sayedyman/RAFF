//! Raff's local-only reading features: the offline dictionary, reading aloud
//! with the device's own voices, and reading statistics kept on this device.
//! Nothing here touches the network: the dictionary is a bundled glossary
//! (the same one the Android app ships), speech runs a system program the
//! reader already has (speech-dispatcher or eSpeak NG), and statistics are
//! a few numbers in `library.json` that never leave the machine.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- dictionary

static DICTIONARY: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();

fn dictionary() -> &'static [(&'static str, &'static str)] {
    DICTIONARY.get_or_init(|| {
        include_str!("dictionary_en_ar.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .collect()
    })
}

/// One dictionary answer: the word as found, its base form when the lookup
/// had to strip an ending, and the meaning in the other language.
#[derive(Clone, Debug, PartialEq)]
pub struct DictHit {
    pub word: String,
    pub base: Option<String>,
    pub meaning: String,
    /// True when the word looked up was Arabic and the meaning is English.
    pub arabic_word: bool,
}

fn strip_arabic_marks(word: &str) -> String {
    word.chars()
        .filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | '\u{0670}'))
        .collect::<String>()
        .replace(['أ', 'إ', 'آ'], "ا")
        .replace('ى', "ي")
        .replace('ة', "ه")
}

/// English base forms to try for an inflected word: books→book, reading→read,
/// studies→study, stopped→stop.
fn english_bases(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    let mut push = |s: String| {
        if s.len() >= 2 && !out.contains(&s) {
            out.push(s);
        }
    };
    if let Some(stem) = word.strip_suffix("ies") {
        push(format!("{stem}y"));
    }
    if let Some(stem) = word.strip_suffix("es") {
        push(stem.to_string());
    }
    if let Some(stem) = word.strip_suffix('s') {
        push(stem.to_string());
    }
    for suffix in ["ing", "ed"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            push(stem.to_string());
            push(format!("{stem}e"));
            // Doubled final consonant: stopped→stop, running→run.
            let mut chars: Vec<char> = stem.chars().collect();
            if chars.len() >= 2 && chars[chars.len() - 1] == chars[chars.len() - 2] {
                chars.pop();
                push(chars.into_iter().collect());
            }
        }
    }
    if let Some(stem) = word.strip_suffix("ly") {
        push(stem.to_string());
    }
    out
}

/// Look one word up in the bundled offline dictionary, English→Arabic or
/// Arabic→English. `None` means the glossary honestly does not have it.
pub fn lookup(raw: &str) -> Option<DictHit> {
    let word: String = raw.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    if word.is_empty() {
        return None;
    }
    let dict = dictionary();
    if pdfcraft_epub::is_rtl_char(word.chars().next()?) {
        let wanted = strip_arabic_marks(&word);
        let bare = wanted.strip_prefix("ال").unwrap_or(&wanted).to_string();
        for candidate in [&wanted, &bare] {
            if let Some((en, _)) = dict.iter().find(|(_, ar)| {
                let ar = strip_arabic_marks(ar);
                &ar == candidate || ar.strip_prefix("ال").is_some_and(|s| s == candidate)
            }) {
                return Some(DictHit {
                    base: (candidate != &wanted).then(|| candidate.clone()),
                    word,
                    meaning: en.to_string(),
                    arabic_word: true,
                });
            }
        }
        return None;
    }
    let lower = word.to_lowercase();
    for base in english_bases(&lower) {
        if let Some((_, ar)) = dict.iter().find(|(en, _)| *en == base) {
            return Some(DictHit {
                base: (base != lower).then_some(base),
                word,
                meaning: ar.to_string(),
                arabic_word: false,
            });
        }
    }
    None
}

/// How many words the bundled glossary holds (shown so its size is honest).
pub fn dictionary_size() -> usize {
    dictionary().len()
}

// ---------------------------------------------------------------------- TTS

/// A speech program found on this device.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeechEngine {
    /// Program name as run (`spd-say`, `espeak-ng`, `espeak`).
    pub program: &'static str,
    /// Voice names it reported, when it can list them.
    pub voices: Vec<String>,
}

/// The device's speech programs, in preference order. Empty means none is
/// installed, and the UI says so instead of pretending to read aloud.
pub fn speech_engines() -> Vec<SpeechEngine> {
    #[cfg(target_arch = "wasm32")]
    {
        Vec::new()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut out = Vec::new();
        for program in ["spd-say", "espeak-ng", "espeak"] {
            if which(program).is_some() {
                out.push(SpeechEngine { program, voices: list_voices(program) });
            }
        }
        out
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn which(program: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|dir| dir.join(program)).find(|p| p.is_file())
}

#[cfg(not(target_arch = "wasm32"))]
fn list_voices(program: &str) -> Vec<String> {
    let args: &[&str] = if program == "spd-say" { &["-L"] } else { &["--voices"] };
    let Ok(output) = std::process::Command::new(program).args(args).output() else { return Vec::new() };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut voices: Vec<String> = Vec::new();
    for line in text.lines().skip(1) {
        // spd-say -L: "NAME  LANGUAGE  VARIANT"; espeak --voices:
        // "Pty Language Age/Gender VoiceName File ...".
        let name = if program == "spd-say" {
            line.split_whitespace().next()
        } else {
            line.split_whitespace().nth(3)
        };
        if let Some(name) = name.filter(|n| !n.is_empty()) {
            if !voices.iter().any(|v| v == name) {
                voices.push(name.to_string());
            }
        }
        if voices.len() >= 200 {
            break;
        }
    }
    voices
}

/// Reading aloud, running. Dropping or stopping it kills the speech program.
pub struct Speaker {
    #[cfg(not(target_arch = "wasm32"))]
    child: Option<std::process::Child>,
    pub program: &'static str,
}

impl Speaker {
    /// Speak `text` with `engine`, in Arabic when the text is Arabic (or the
    /// caller says so), at `rate` (0.5 slow … 2.0 fast). The text goes over
    /// stdin, never through a shell.
    pub fn speak(engine: &SpeechEngine, text: &str, arabic: bool, voice: Option<&str>, rate: f32) -> Result<Speaker, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (engine, text, arabic, voice, rate);
            Err("Reading aloud needs the desktop app".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::io::Write as _;
            let mut command = std::process::Command::new(engine.program);
            match engine.program {
                "spd-say" => {
                    command.arg("-l").arg(if arabic { "ar" } else { "en" });
                    // speech-dispatcher rate is -100..100.
                    command.arg("-r").arg((((rate - 1.0) * 60.0) as i32).clamp(-100, 100).to_string());
                    if let Some(voice) = voice.filter(|v| !v.is_empty()) {
                        command.arg("-y").arg(voice);
                    }
                    command.arg("-e"); // read the text from stdin
                }
                _ => {
                    // eSpeak: -v voice/language, -s words per minute (~175 normal).
                    let fallback = if arabic { "ar" } else { "en" };
                    command.arg("-v").arg(voice.filter(|v| !v.is_empty()).unwrap_or(fallback));
                    command.arg("-s").arg(((175.0 * rate) as i32).clamp(80, 450).to_string());
                    command.arg("--stdin");
                }
            }
            let mut child = command
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            Ok(Speaker { child: Some(child), program: engine.program })
        }
    }

    /// Whether the speech program is still talking.
    pub fn talking(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            match &mut self.child {
                Some(child) => matches!(child.try_wait(), Ok(None)),
                None => false,
            }
        }
    }

    pub fn stop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------------------------------------------------------------- statistics

/// One day of reading, kept only on this device.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DayStats {
    /// Seconds with a book open in front of the reader.
    pub seconds: u64,
    /// Pages/chapters moved to (forward or back, each landing counts once).
    pub pages: u64,
}

/// Local reading statistics: per-day totals and per-book seconds. No account,
/// no network, nothing leaves `library.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingStats {
    /// "2027-01-02" → that day.
    pub days: HashMap<String, DayStats>,
    /// Book path → seconds spent in it.
    pub book_seconds: HashMap<String, u64>,
    pub sessions: u64,
}

impl ReadingStats {
    pub fn today_key() -> String {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }

    pub fn add_seconds(&mut self, book: Option<&str>, seconds: u64) {
        if seconds == 0 {
            return;
        }
        self.days.entry(Self::today_key()).or_default().seconds += seconds;
        if let Some(book) = book {
            *self.book_seconds.entry(book.to_string()).or_default() += seconds;
        }
    }

    pub fn add_page(&mut self) {
        self.days.entry(Self::today_key()).or_default().pages += 1;
    }

    pub fn total_seconds(&self) -> u64 {
        self.days.values().map(|d| d.seconds).sum()
    }

    pub fn total_pages(&self) -> u64 {
        self.days.values().map(|d| d.pages).sum()
    }

    pub fn today(&self) -> DayStats {
        self.days.get(&Self::today_key()).copied().unwrap_or_default()
    }

    /// Consecutive days with any reading, ending today (or yesterday, so an
    /// unstarted today does not break the chain the reader built).
    pub fn streak(&self) -> u64 {
        let mut streak = 0;
        let mut day = chrono::Local::now().date_naive();
        loop {
            let key = day.format("%Y-%m-%d").to_string();
            let read = self.days.get(&key).is_some_and(|d| d.seconds > 0 || d.pages > 0);
            if read {
                streak += 1;
            } else if streak > 0 || day != chrono::Local::now().date_naive() {
                break;
            }
            match day.pred_opt() {
                Some(prev) => day = prev,
                None => break,
            }
            if streak > 3650 {
                break;
            }
        }
        streak
    }

    /// The last `n` days, oldest first: (date key, stats).
    pub fn last_days(&self, n: i64) -> Vec<(String, DayStats)> {
        let today = chrono::Local::now().date_naive();
        (0..n)
            .rev()
            .filter_map(|back| {
                let day = today.checked_sub_days(chrono::Days::new(back as u64))?;
                let key = day.format("%Y-%m-%d").to_string();
                Some((key.clone(), self.days.get(&key).copied().unwrap_or_default()))
            })
            .collect()
    }
}

/// "1 h 25 min" / "12 min" / "40 s", for the statistics page.
pub fn human_duration(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if h > 0 {
        format!("{h} h {m} min")
    } else if m > 0 {
        format!("{m} min")
    } else {
        format!("{s} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_both_ways_with_endings() {
        assert_eq!(lookup("book").unwrap().meaning, "كتاب");
        assert_eq!(lookup("Books").unwrap().base.as_deref(), Some("book"));
        assert_eq!(lookup("reading").unwrap().meaning, "قراءة");
        assert_eq!(lookup("studies").unwrap().base.as_deref(), Some("study"));
        let ar = lookup("الكتاب").unwrap();
        assert!(ar.arabic_word && ar.meaning == "book");
        assert!(lookup("xylophonezz").is_none());
        assert!(dictionary_size() > 1500, "{}", dictionary_size());
    }

    #[test]
    fn stats_streak_and_totals() {
        let mut stats = ReadingStats::default();
        stats.add_seconds(Some("/books/a.pdf"), 90);
        stats.add_page();
        assert_eq!(stats.today().seconds, 90);
        assert_eq!(stats.total_pages(), 1);
        assert_eq!(stats.streak(), 1);
        assert_eq!(human_duration(3661), "1 h 1 min");
    }
}

impl crate::PdfCraftApp {
    /// Show the offline dictionary card for the first word of `text`
    /// (a selection, or a tapped word).
    pub fn show_dictionary(&mut self, text: &str) {
        let word = text.split_whitespace().next().unwrap_or_default();
        match lookup(word) {
            Some(hit) => {
                let mut lines = hit.meaning.clone();
                if let Some(base) = &hit.base {
                    lines = format!("{base}\n{lines}");
                }
                self.dict_card = Some((hit.word, lines));
            }
            None => {
                self.dict_card = Some((
                    word.trim_matches(|c: char| !c.is_alphanumeric()).to_string(),
                    crate::i18n::t("Not in the offline dictionary").to_string(),
                ));
            }
        }
    }

    /// Read `text` aloud with the first system voice program found, or say
    /// plainly that none is installed (and how to get one).
    pub fn speak_text(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let engines = speech_engines();
        let Some(engine) = engines.first() else {
            self.notify_tr("No system voice found. Install speech-dispatcher or espeak-ng to hear books read aloud.");
            return;
        };
        let arabic = pdfcraft_epub::text_is_rtl(text);
        match Speaker::speak(engine, text, arabic, None, 1.0) {
            Ok(speaker) => self.speaker = Some(speaker),
            Err(e) => self.notify_fmt("Couldn't start reading aloud: {e}", &[("e", &e)]),
        }
    }

    pub fn stop_speaking(&mut self) {
        if let Some(mut speaker) = self.speaker.take() {
            speaker.stop();
        }
    }
}
