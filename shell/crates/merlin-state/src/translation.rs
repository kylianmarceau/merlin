//! Translating pages on this Mac: which of Mozilla's models a language needs,
//! when a page is offered a translation, and what the offer says. The work is
//! `merlin-shell`'s `translate.rs`; the words come from the page through
//! `resources/Translation/page.js`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Every model goes to English or from it, so other pairs go through it.
const ENGLISH: &str = "en";

/// The languages there are models for, as a person reads them.
const NAMES: [(&str, &str); 58] = [
    ("af", "Afrikaans"),
    ("sq", "Albanian"),
    ("ar", "Arabic"),
    ("az", "Azerbaijani"),
    ("eu", "Basque"),
    ("be", "Belarusian"),
    ("bn", "Bengali"),
    ("bs", "Bosnian"),
    ("bg", "Bulgarian"),
    ("ca", "Catalan"),
    ("zh-Hans", "Chinese (Simplified)"),
    ("zh-Hant", "Chinese (Traditional)"),
    ("hr", "Croatian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    (ENGLISH, "English"),
    ("et", "Estonian"),
    ("tl", "Filipino"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("gl", "Galician"),
    ("de", "German"),
    ("el", "Greek"),
    ("gu", "Gujarati"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("kn", "Kannada"),
    ("ko", "Korean"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("ms", "Malay"),
    ("ml", "Malayalam"),
    ("mr", "Marathi"),
    ("nb", "Norwegian"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sr", "Serbian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("es", "Spanish"),
    ("sv", "Swedish"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("ug", "Uyghur"),
    ("vi", "Vietnamese"),
];

/// What a language is called, or its code when there is no model for it.
pub fn language_name(code: &str) -> &str {
    NAMES.iter().find(|(known, _)| *known == code).map_or(code, |(_, name)| name)
}

/// The model's name for a language tag a page, macOS or its language
/// recogniser writes: "de-AT" is "de", "zh-TW" is "zh-Hant".
pub fn language(tag: &str) -> Option<&'static str> {
    let mut parts = tag.trim().split(['-', '_']).map(str::to_ascii_lowercase);
    let first = parts.next()?;
    let first = match first.as_str() {
        "zh" => {
            let traditional = parts.any(|part| matches!(part.as_str(), "hant" | "tw" | "hk" | "mo"));
            return Some(if traditional { "zh-Hant" } else { "zh-Hans" });
        }
        "no" | "nn" => "nb",
        "iw" => "he",
        "in" => "id",
        "fil" => "tl",
        other => other,
    };
    NAMES.iter().find(|(known, _)| *known == first).map(|(known, _)| *known)
}

/// One file of a model, and what it must be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    /// "model", "lex", "vocab", or "srcvocab" and "trgvocab".
    pub kind: String,
    /// Under Mozilla's address for them, packed with Zstandard.
    pub location: String,
    pub hash: String,
    pub size: u64,
    pub unpacked_hash: String,
    pub unpacked_size: u64,
}

/// From one language to another.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pair {
    pub from: String,
    pub to: String,
}

impl Pair {
    /// Its name for the translator, and for its folder.
    pub fn key(&self) -> String {
        format!("{}>{}", self.from, self.to)
    }
    pub fn folder(&self) -> String {
        format!("{}-to-{}", self.from, self.to)
    }
}

/// Mozilla's record of a file, in the list Merlin ships and in the live one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    file_type: String,
    version: String,
    #[serde(default)]
    architecture: String,
    source_language: String,
    target_language: String,
    decompressed_hash: String,
    decompressed_size: u64,
    #[serde(default, rename = "filter_expression")]
    filter: String,
    attachment: Attachment,
}
#[derive(Deserialize)]
struct Attachment {
    location: String,
    hash: String,
    size: u64,
}

/// Every model there is, by its languages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Models(BTreeMap<Pair, Vec<ModelFile>>);

/// What makes one model better than another: its version, then its size.
type Rank = (Vec<u32>, u8);

fn rank(record: &Record) -> Option<Rank> {
    // A letter in the version is a test; a condition is for a phone or a test
    // version of Firefox, except the one that says "not on a phone".
    let version = record.version.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u32>>>()?;
    if !record.filter.is_empty() && record.filter.trim() != "env.appinfo.OS != 'Android'" {
        return None;
    }
    let size = match record.architecture.as_str() {
        "base" => 2,
        "base-memory" => 1,
        _ => 0,
    };
    Some((version, size))
}

impl Models {
    /// Reads a list in Mozilla's form (`{"data": [...]}`), keeping the best
    /// whole model of each pair.
    pub fn parse(json: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct List {
            data: Vec<serde_json::Value>,
        }
        let mut found: BTreeMap<Pair, BTreeMap<Rank, Vec<ModelFile>>> = BTreeMap::new();
        for value in serde_json::from_str::<List>(json).ok()?.data {
            let Ok(record) = serde_json::from_value::<Record>(value) else { continue };
            let Some(rank) = rank(&record) else { continue };
            let pair = Pair { from: record.source_language, to: record.target_language };
            let known = NAMES.iter().any(|(code, _)| *code == pair.from) && NAMES.iter().any(|(code, _)| *code == pair.to);
            let plain = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'/' | b'.'));
            if !known || !plain(&record.attachment.location) || record.attachment.location.contains("..") {
                continue;
            }
            found.entry(pair).or_default().entry(rank).or_default().push(ModelFile {
                kind: record.file_type,
                location: record.attachment.location,
                hash: record.attachment.hash,
                size: record.attachment.size,
                unpacked_hash: record.decompressed_hash,
                unpacked_size: record.decompressed_size,
            });
        }
        let best = found.into_iter().filter_map(|(pair, all)| {
            let whole = all.into_values().rev().find(|files| {
                let has = |kind: &str| files.iter().filter(|file| file.kind == kind).count() == 1;
                has("model")
                    && has("lex")
                    && (files.len() == 3 && has("vocab") || files.len() == 4 && has("srcvocab") && has("trgvocab"))
            });
            Some((pair, whole?))
        });
        let models = Self(best.collect());
        (!models.0.is_empty()).then_some(models)
    }

    pub fn files(&self, pair: &Pair) -> &[ModelFile] {
        self.0.get(pair).map_or(&[], Vec::as_slice)
    }

    /// The models that take `from` to `to`, one or two.
    pub fn route(&self, from: &str, to: &str) -> Option<Vec<Pair>> {
        if from == to {
            return None;
        }
        let pair = |from: &str, to: &str| Pair { from: from.to_owned(), to: to.to_owned() };
        let chain =
            if from == ENGLISH || to == ENGLISH { vec![pair(from, to)] } else { vec![pair(from, ENGLISH), pair(ENGLISH, to)] };
        chain.iter().all(|pair| self.0.contains_key(pair)).then_some(chain)
    }

    /// The languages a page can be translated to, by name.
    pub fn targets(&self) -> Vec<(&'static str, &'static str)> {
        let has = |code: &str| code == ENGLISH || self.0.keys().any(|pair| pair.to == code);
        NAMES.into_iter().filter(|(code, _)| has(code)).collect()
    }
}

/// What was chosen about translating (`MerlinShell.translation`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslationRules {
    /// The language to read in; none is the Mac's first one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Pages in these are translated at once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub always: Vec<String>,
    /// Pages in these, and on these sites, are never offered it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub never: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<String>,
}

fn set(list: &mut Vec<String>, value: &str, on: bool) {
    list.retain(|known| known != value);
    if on {
        list.push(value.to_owned());
    }
}

impl TranslationRules {
    pub fn set_always(&mut self, language: &str, on: bool) {
        set(&mut self.always, language, on);
        if on {
            set(&mut self.never, language, false);
        }
    }
    pub fn set_never(&mut self, language: &str, on: bool) {
        set(&mut self.never, language, on);
        if on {
            set(&mut self.always, language, false);
        }
    }
    pub fn set_site(&mut self, host: &str, on: bool) {
        set(&mut self.sites, site(host), on);
    }

    pub fn parse(raw: &str) -> Option<Self> {
        serde_json::from_str(raw).ok()
    }
    pub fn encode(&self) -> Option<String> {
        (*self != Self::default()).then(|| serde_json::to_string(self).unwrap_or_default())
    }

    /// The language to read in, given the Mac's own, first one first.
    pub fn target(&self, spoken: &[String], models: &Models) -> &'static str {
        let known = models.targets();
        let chosen = self.to.as_deref().and_then(language);
        let own = spoken.iter().find_map(|tag| language(tag));
        chosen.or(own).filter(|code| known.iter().any(|(known, _)| known == code)).unwrap_or(ENGLISH)
    }
}

fn site(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// What a page says of itself and how it reads.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PageLook {
    pub url: String,
    /// Its `lang` attribute.
    pub says: String,
    pub words: String,
    /// It asks not to be translated.
    pub refuses: bool,
    /// It is translated already.
    pub on: bool,
}

/// A page needs this many letters before its language is worth a guess.
const LETTERS: usize = 60;
/// How sure macOS must be when the page says nothing, or something else.
const SURE: f64 = 0.8;
const LIKELY: f64 = 0.4;

/// The language a page is in: how it reads, from macOS's recogniser with how
/// sure it is, unless that is a doubtful guess and the page says another.
pub fn page_language(look: &PageLook, reads: Option<(&str, f64)>) -> Option<&'static str> {
    if look.words.chars().filter(|c| c.is_alphabetic()).count() < LETTERS {
        return None;
    }
    let (reads, sure) = reads?;
    let reads = language(reads)?;
    let says = language(&look.says);
    (sure >= SURE || (sure >= LIKELY && says == Some(reads))).then_some(reads)
}

/// What to do with a page in `from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Nothing,
    Ask,
    Translate,
}

/// `offers` is the setting; `spoken` the Mac's languages.
pub fn offer(
    from: &str,
    host: &str,
    refuses: bool,
    (rules, offers): (&TranslationRules, bool),
    spoken: &[String],
    models: &Models,
) -> Offer {
    if models.route(from, rules.target(spoken, models)).is_none() || rules.sites.iter().any(|known| known == site(host)) {
        return Offer::Nothing;
    }
    if rules.always.iter().any(|known| known == from) {
        return Offer::Translate;
    }
    let reads = spoken.iter().any(|tag| language(tag) == Some(from));
    if !offers || refuses || reads || rules.never.iter().any(|known| known == from) {
        return Offer::Nothing;
    }
    Offer::Ask
}

/// How far a page's translation is.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Offered,
    /// Its models are coming: how much of how much.
    Getting {
        got: u64,
        total: u64,
    },
    /// What shows is being translated, from 0 to 1.
    Working(f32),
    Done,
    Failed(Trouble),
}

/// Why it stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// A model didn't come.
    Download,
    /// The page or the translator gave no answer.
    Work,
}

/// A page's translation, as the pill and the page controls show it.
#[derive(Clone, Debug, PartialEq)]
pub struct Translation {
    pub from: &'static str,
    pub to: &'static str,
    pub phase: Phase,
    /// The pill was closed.
    pub closed: bool,
}

impl Translation {
    pub fn working(&self) -> bool {
        matches!(self.phase, Phase::Getting { .. } | Phase::Working(_))
    }

    /// What the pill says.
    pub fn said(&self) -> String {
        let from = language_name(self.from);
        match &self.phase {
            Phase::Offered => format!("This page is in {from}"),
            Phase::Getting { total, .. } => format!("Getting {from}, {} MB, just this once", megabytes(*total)),
            Phase::Working(_) => "Translating…".to_owned(),
            Phase::Done => format!("Translated from {from}"),
            Phase::Failed(Trouble::Download) => format!("{from} didn’t download"),
            Phase::Failed(Trouble::Work) => "This page couldn’t be translated".to_owned(),
        }
    }

    /// How far its line is along, while it works.
    pub fn progress(&self) -> Option<f32> {
        match self.phase {
            Phase::Getting { got, total } => Some(if total == 0 { 0.0 } else { (got as f64 / total as f64) as f32 }),
            Phase::Working(share) => Some(share),
            _ => None,
        }
        .map(|share| share.clamp(0.0, 1.0))
    }

    /// The tile in the page controls: what it says, and whether it is on.
    pub fn tile(&self) -> (String, bool) {
        match self.phase {
            Phase::Offered | Phase::Failed(_) => (format!("Translate to {}", language_name(self.to)), false),
            _ => (format!("Show the {} page", language_name(self.from)), true),
        }
    }
}

/// Whole megabytes, at least one.
pub fn megabytes(bytes: u64) -> u64 {
    ((bytes as f64 / 1e6).round() as u64).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Models {
        Models::parse(include_str!("../../../resources/Translation/models.json")).expect("the list Merlin ships")
    }
    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_owned()).collect()
    }
    fn look(words: &str, says: &str) -> PageLook {
        PageLook { words: words.into(), says: says.into(), ..Default::default() }
    }
    const GERMAN: &str = "Die letzten Lampen der Küste brennen noch, aber nicht mehr lange, sagt die Leiterin.";

    #[test]
    fn the_shipped_list_has_a_whole_model_for_every_language() {
        let models = shipped();
        for (code, name) in NAMES {
            if code == ENGLISH {
                continue;
            }
            let route = models.route(code, ENGLISH).unwrap_or_else(|| panic!("{name} can't be read"));
            let size: u64 = models.files(&route[0]).iter().map(|file| file.size).sum();
            assert!((10_000_000..80_000_000).contains(&size), "{name} is {size}");
        }
        assert_eq!(models.targets().len(), NAMES.len(), "and one to be read in");
        assert_eq!(models.route("de", "fr").unwrap().iter().map(Pair::key).collect::<Vec<_>>(), ["de>en", "en>fr"]);
        assert_eq!((models.route("de", "de"), models.route("xx", "en")), (None, None));
    }

    #[test]
    fn the_best_whole_model_is_chosen() {
        let file = |kind: &str, version: &str, size: &str, filter: &str| {
            format!(
                r#"{{"fileType":"{kind}","version":"{version}","architecture":"{size}","sourceLanguage":"de","targetLanguage":"en",
                "decompressedHash":"d","decompressedSize":1,"filter_expression":"{filter}","attachment":{{"location":"{version}/{size}","hash":"h","size":2}}}}"#
            )
        };
        let set = |version: &str, size: &str, filter: &str| {
            ["model", "lex", "vocab"].map(|kind| file(kind, version, size, filter)).join(",")
        };
        let chosen = |sets: &[String]| {
            let models = Models::parse(&format!(r#"{{"data":[{{"odd":1}},{}]}}"#, sets.join(",")))?;
            Some(models.files(&models.route("de", "en")?[0])[0].location.clone())
        };
        let old = set("3.0", "base-memory", "");
        assert_eq!(chosen(&[old.clone(), set("3.1", "tiny", "")]).as_deref(), Some("3.1/tiny"));
        assert_eq!(chosen(&[old.clone(), set("3.0", "tiny", "")]).as_deref(), Some("3.0/base-memory"));
        for unfit in
            [set("4.0a1", "base", ""), set("4.0", "base", "env.appinfo.OS == 'Android'"), file("model", "4.0", "base", "")]
        {
            assert_eq!(chosen(&[old.clone(), unfit]).as_deref(), Some("3.0/base-memory"));
        }
        assert_eq!(Models::parse("{\"data\":[]}"), None);
        assert_eq!(Models::parse(&format!("{{\"data\":[{}]}}", old.replace("3.0/base-memory", "../elsewhere"))), None);
    }

    #[test]
    fn language_tags() {
        for (tag, code) in [
            ("de-AT", "de"),
            ("zh-TW", "zh-Hant"),
            ("zh", "zh-Hans"),
            ("zh-Hant-HK", "zh-Hant"),
            ("no", "nb"),
            ("EN_us", "en"),
            ("fil", "tl"),
        ] {
            assert_eq!(language(tag), Some(code), "{tag}");
        }
        assert_eq!((language(""), language("und"), language("tlh")), (None, None, None));
        assert_eq!((language_name("de"), language_name("tlh")), ("German", "tlh"));
    }

    #[test]
    fn a_page_is_in_what_it_reads_as() {
        assert_eq!(page_language(&look(GERMAN, "en"), Some(("de", 0.99))), Some("de"), "many pages say the wrong one");
        assert_eq!(page_language(&look(GERMAN, "de-DE"), Some(("de", 0.5))), Some("de"));
        assert_eq!(page_language(&look(GERMAN, ""), Some(("de", 0.5))), None);
        assert_eq!(page_language(&look("Startseite", "de"), Some(("de", 0.99))), None, "too little to tell");
        assert_eq!(page_language(&look(GERMAN, "de"), None), None);
    }

    #[test]
    fn when_it_is_offered() {
        let (models, spoken) = (shipped(), tags(&["en-ZA", "af-ZA"]));
        let mut rules = TranslationRules::default();
        let asked = |rules: &TranslationRules, from: &str, refuses, offers| {
            offer(from, "www.kueste.example", refuses, (rules, offers), &spoken, &models)
        };
        assert_eq!(asked(&rules, "de", false, true), Offer::Ask);
        assert_eq!(asked(&rules, "af", false, true), Offer::Nothing, "they read it");
        assert_eq!(asked(&rules, "en", false, true), Offer::Nothing);
        assert_eq!(asked(&rules, "de", true, true), Offer::Nothing, "the page asks not to be");
        assert_eq!(asked(&rules, "de", false, false), Offer::Nothing, "the setting is off");
        rules.set_never("de", true);
        assert_eq!(asked(&rules, "de", false, true), Offer::Nothing);
        rules.set_always("de", true);
        assert!(rules.never.is_empty(), "one or the other");
        assert_eq!(asked(&rules, "de", true, false), Offer::Translate);
        rules.set_site("www.kueste.example", true);
        assert_eq!(asked(&rules, "de", false, true), Offer::Nothing);
        rules.set_site("kueste.example", false);
        assert_eq!(asked(&rules, "de", false, true), Offer::Translate);
    }

    #[test]
    fn it_is_read_in_the_macs_language_unless_another_is_chosen() {
        let models = shipped();
        let mut rules = TranslationRules::default();
        assert_eq!(rules.target(&tags(&["fr-CA", "en"]), &models), "fr");
        assert_eq!(rules.target(&tags(&["tlh"]), &models), ENGLISH);
        rules.to = Some("it".into());
        assert_eq!(rules.target(&tags(&["fr-CA"]), &models), "it");
        assert_eq!(rules.encode().as_deref(), Some(r#"{"to":"it"}"#));
        assert_eq!(TranslationRules::parse(r#"{"to":"it"}"#), Some(rules));
        assert_eq!(TranslationRules::default().encode(), None);
    }

    #[test]
    fn what_the_pill_says() {
        let mut page = Translation { from: "de", to: "en", phase: Phase::Offered, closed: false };
        assert_eq!((page.said(), page.progress()), ("This page is in German".into(), None));
        assert_eq!(page.tile(), ("Translate to English".into(), false));
        page.phase = Phase::Getting { got: 6_000_000, total: 23_900_000 };
        assert_eq!(page.said(), "Getting German, 24 MB, just this once");
        assert!((page.progress().unwrap() - 0.251).abs() < 0.001);
        assert_eq!(page.tile(), ("Show the German page".into(), true));
        page.phase = Phase::Failed(Trouble::Download);
        assert_eq!((page.said(), page.tile().1), ("German didn’t download".into(), false));
    }
}
