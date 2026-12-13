//! The person's own entries as guidance for the generator: `rules/added.json` (what `lyk add`
//! writes) and, at deploy, the outlines of keymux's private `00-user.json`.
//!
//! An added entry whose text is a plain word the theory knows (lowercase letters and apostrophes,
//! with a pronunciation or a frequency rank) is that word's **preferred outline**
//! ([`Origin::Preferred`]): claimed before any word settles, so it is always the word's own
//! outline, but not a lock: the word still competes for its other outlines at its full weight and
//! keeps the one it would have had as another way in, the words it displaces settle again, and its
//! family follows its shape (`read` `RAED`, `reading` `RAEGD`). Any other entry (a name the
//! theory has no sounds for, a phrase, a symbol, a command) only **reserves** its outline: no
//! generated entry takes it. A private entry only ever reserves, so its text never reaches the
//! generated files.
//!
//! Two of the person's own entries on one outline are reported, never settled by a guess: two
//! added entries with different texts reserve the outline for neither; a private entry beats an
//! added one (keymux loads `00-user.json` first); an added entry beats a memorized outline
//! (`rules/memorized.toml`) of another word on the same outline, as keymux does (`00-lyk-added.json`
//! loads first), and the memorized outline is reported as given up. See
//! `site/reference/added-entries.json`.

use super::{Book, Origin};
use crate::stroke::{Stroke, parse_outline, render_outline};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// `rules/added.json` as this binary was built with it; a build from a checkout reads the file
/// itself ([`Pins::current`]), so an entry added since is not missed.
const BUILT_IN: &str = include_str!("../../rules/added.json");

/// Where an entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// `rules/added.json`
    Added,
    /// keymux's `00-user.json`: reserved only, never written into the generated files
    Private,
}

/// One entry: its outline as written, and its text.
#[derive(Debug, Clone)]
pub struct Pin {
    pub key: String,
    pub text: String,
    pub source: Source,
}

/// The person's entries the generator works around.
#[derive(Debug, Clone, Default)]
pub struct Pins {
    pub entries: Vec<Pin>,
    /// The deployed short notation, to read an outline written with a symbol the rules' base
    /// aliases do not have
    pub notation: Option<crate::notation::Notation>,
}

/// The entries of a steno JSON dictionary that map an outline to text, in key order.
fn read_map(text: &str, source: Source) -> Result<Vec<Pin>> {
    let value: serde_json::Value = serde_json::from_str(text).context("not JSON")?;
    let map = value.as_object().context("not a JSON object")?;
    let mut pins: Vec<Pin> = map
        .iter()
        .filter_map(|(key, text)| Some(Pin { key: key.clone(), text: text.as_str()?.to_owned(), source }))
        .collect();
    pins.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(pins)
}

impl Pins {
    /// `rules/added.json` as built in.
    pub fn built_in() -> Result<Self> {
        Ok(Self { entries: read_map(BUILT_IN, Source::Added).context("rules/added.json")?, notation: None })
    }

    /// `rules/added.json` as it is now ([`added_path`]), else as built in; with the notation of the
    /// built dictionary in `built`, when there is one, to read its outlines.
    pub fn current(built: &Path) -> Result<Self> {
        let mut pins = match added_path().filter(|p| p.is_file()) {
            Some(path) => {
                let text = std::fs::read_to_string(&path).with_context(|| path.display().to_string())?;
                Self { entries: read_map(&text, Source::Added).with_context(|| path.display().to_string())?, notation: None }
            }
            None => Self::built_in()?,
        };
        pins.notation = std::fs::read_to_string(built.join(crate::notation::FILE)).ok().and_then(|t| crate::notation::Notation::from_json(&t));
        Ok(pins)
    }

    /// Add the outlines of keymux's private dictionary at `path`, if there is one: reserved only.
    pub fn add_private(&mut self, path: &Path) -> Result<usize> {
        let Ok(text) = std::fs::read_to_string(path) else { return Ok(0) };
        let found = read_map(&text, Source::Private).with_context(|| path.display().to_string())?;
        let n = found.len();
        self.entries.extend(found);
        Ok(n)
    }

    /// A hash of every entry, for the deploy cache.
    pub fn hash(&self) -> u64 {
        let mut hash = FNV_OFFSET;
        for pin in &self.entries {
            for part in [pin.key.as_str(), "\u{1}", pin.text.as_str(), if pin.source == Source::Added { "\u{2}" } else { "\u{3}" }] {
                hash = fnv(hash, part.as_bytes());
            }
        }
        hash
    }

    /// `key` as strokes: the rules' own notation first (as `rules/memorized.toml` is read), then
    /// the deployed notation, then raw keys. Exactly the strokes written: no join key is added.
    pub fn parse(&self, rules: &crate::rules::Rules, key: &str) -> Option<Vec<Stroke>> {
        crate::notation::parse_rules_outline(rules, key)
            .or_else(|| self.notation.as_ref().and_then(|n| n.parse_outline(key)))
            .or_else(|| parse_outline(key))
            .filter(|o| !o.is_empty())
    }
}

pub const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a over `bytes`, from `hash`.
pub fn fnv(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// The entries file a build reads, without writing anything: `LYK_ADDED`, the current folder's
/// when it is a checkout, the repository `lyk add` records in (`LYK_REPO`, else the one it
/// remembered), else the user's data folder.
pub fn added_path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(path) = var("LYK_ADDED") {
        return Some(path);
    }
    if crate::paths::is_checkout(Path::new(".")) {
        return Some(PathBuf::from(crate::add::ENTRIES));
    }
    let home = var("HOME");
    let remembered = var("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config"))).map(|c| c.join("lyk/repo"));
    let repo = var("LYK_REPO")
        .or_else(|| remembered.and_then(|p| std::fs::read_to_string(p).ok()).map(|p| PathBuf::from(p.trim())))
        .filter(|p| crate::paths::is_checkout(p));
    if let Some(repo) = repo {
        return Some(repo.join(crate::add::ENTRIES));
    }
    var("XDG_DATA_HOME").or_else(|| home.map(|h| h.join(".local/share"))).map(|d| d.join("lyk/added.json"))
}

/// What placing the entries did: written beside the built dictionary (`.lyk-pins.json`) for
/// `lyk deploy`'s report.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Each preferred outline placed: word, outline
    pub preferred: Vec<(String, String)>,
    /// Added entries that only reserve their outline
    pub reserved: usize,
    /// Private entries reserved
    pub private: usize,
    /// A memorized outline an added entry for another word took: word, outline
    pub memorized_given_up: Vec<(String, String)>,
    /// What needs the person's decision, in plain words
    pub conflicts: Vec<String>,
}

impl Report {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The number bar alone: the name lane's first stroke.
const NUMBER_BAR: u32 = 1;

/// The file the report is written to, beside the built dictionary.
pub const REPORT_FILE: &str = ".lyk-pins.json";

/// Whether `text` is a word the theory writes: lowercase letters and apostrophes, starting with a
/// letter, that has a pronunciation or a frequency rank.
pub fn is_word(setup: &crate::analysis::Setup, text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && text.chars().all(|c| c.is_ascii_lowercase() || c == '\'')
        && (setup.pron.contains_key(text) || setup.rank.contains_key(text))
}

/// The outcome of [`place`]: the report, and the words with a preferred outline.
pub struct Placed {
    pub report: Report,
    pub words: HashSet<String>,
    /// Every outline text an entry holds (preferred or reserved)
    pub texts: HashSet<String>,
}

/// Place every entry in `book` (after the reserved strokes, the suffixes and the pronoun, before
/// anything else): a private entry reserves its outline, an added word entry is placed as the
/// word's [`Origin::Preferred`] outline, any other added entry reserves its outline. An outline
/// already held is reported and left as it is. `is_word` says which texts are words.
pub fn place(rules: &crate::rules::Rules, pins: &Pins, is_word: &dyn Fn(&str) -> bool, book: &mut Book) -> Placed {
    let mut report = Report::default();
    let mut words = HashSet::new();
    let mut texts = HashSet::new();
    // Every entry on each outline, private first (keymux loads them first)
    let mut by_outline: BTreeMap<String, (Vec<Stroke>, Vec<&Pin>)> = BTreeMap::new();
    for pin in pins.entries.iter().filter(|p| p.source == Source::Private).chain(pins.entries.iter().filter(|p| p.source == Source::Added)) {
        let Some(outline) = pins.parse(rules, &pin.key) else {
            if pin.source == Source::Added {
                report.conflicts.push(format!("`{}` ({:?}) in rules/added.json is not an outline: left out", pin.key, pin.text));
            }
            continue;
        };
        by_outline.entry(render_outline(&outline)).or_insert_with(|| (outline, Vec::new())).1.push(pin);
    }
    for (text, (outline, found)) in by_outline {
        let private = found.iter().any(|p| p.source == Source::Private);
        let added: Vec<&&Pin> = found.iter().filter(|p| p.source == Source::Added).collect();
        let mut added_texts: Vec<&str> = added.iter().map(|p| p.text.as_str()).collect();
        added_texts.sort_unstable();
        added_texts.dedup();
        if let Some(holder) = book.taken.get(&text) {
            if !added.is_empty() {
                report.conflicts.push(format!(
                    "your entry `{}` ({:?}) is on a stroke the theory reserves for {holder}: yours types live, the theory's entry is shadowed",
                    added[0].key, added[0].text
                ));
            }
            continue;
        }
        texts.insert(text.clone());
        if private {
            report.private += 1;
            if let Some(pin) = added.first() {
                report.conflicts.push(format!(
                    "your entry `{}` ({:?}) is on the same stroke as a private entry in 00-user.json, which types live: one of them should move",
                    pin.key, pin.text
                ));
            }
            book.taken.insert(text, "a private entry".to_owned());
            continue;
        }
        if added_texts.len() > 1 {
            report.conflicts.push(format!(
                "rules/added.json has {} on the same stroke {}: only one can type; the stroke is kept free for them",
                added_texts.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>().join(" and "),
                added[0].key
            ));
            book.taken.insert(text, "your added entries".to_owned());
            continue;
        }
        let pin = added[0];
        // An outline on the name lane (`#` alone, then the name: `#/LIST` for *liszt*) is a name's,
        // read by the name lane, never a word's preferred outline
        let name_lane = outline.first().is_some_and(|s| s.0 == NUMBER_BAR);
        if is_word(&pin.text) && !name_lane {
            words.insert(pin.text.clone());
            report.preferred.push((pin.text.clone(), pin.key.clone()));
            book.place(&pin.text, outline, Origin::Preferred, text);
        } else {
            report.reserved += 1;
            book.taken.insert(text, format!("your entry {:?}", pin.text));
        }
    }
    Placed { report, words, texts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn rules() -> &'static crate::rules::Rules {
        static RULES: std::sync::LazyLock<crate::rules::Rules> = std::sync::LazyLock::new(|| crate::rules::Rules::built_in().unwrap());
        &RULES
    }

    fn pins(entries: &[(&str, &str, Source)]) -> Pins {
        Pins {
            entries: entries.iter().map(|(k, t, s)| Pin { key: (*k).to_owned(), text: (*t).to_owned(), source: *s }).collect(),
            notation: None,
        }
    }

    fn book(taken: &[(&str, &str)]) -> Book {
        Book {
            entries: Vec::new(),
            taken: taken.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
            unresolved: Vec::new(),
            splits: HashMap::new(),
        }
    }

    #[test]
    fn every_built_in_entry_reads_as_an_outline() {
        let pins = Pins::built_in().unwrap();
        assert!(!pins.entries.is_empty());
        for pin in &pins.entries {
            assert!(pins.parse(rules(), &pin.key).is_some(), "{} ({:?}) does not parse", pin.key, pin.text);
        }
    }

    #[test]
    fn a_word_is_preferred_and_anything_else_only_reserves() {
        let words = |t: &str| matches!(t, "cat" | "mother");
        let mut book = book(&[]);
        let placed = place(rules(), &pins(&[("KAT", "cat", Source::Added), ("NIR/+I", "niri", Source::Added), ("ST", "is it", Source::Added), ("#/KAT", "mother", Source::Added)]), &words, &mut book);
        assert_eq!(placed.report.preferred, [("cat".to_owned(), "KAT".to_owned())]);
        assert_eq!(placed.report.reserved, 3, "a name-lane outline only reserves, even for a word");
        assert_eq!(placed.report.conflicts, Vec::<String>::new());
        assert_eq!(book.entries.len(), 1);
        assert_eq!(book.entries[0].origin, Origin::Preferred);
        assert!(book.taken.contains_key("TPHEUR/+EU"), "{:?}", book.taken);
        assert!(book.taken.contains_key("ST"));
    }

    #[test]
    fn the_strokes_are_kept_exactly_as_written() {
        let mut book = book(&[]);
        place(rules(), &pins(&[("TKOG/TKOG", "dogdog", Source::Added)]), &|_| true, &mut book);
        assert_eq!(render_outline(&book.entries[0].outline), "TKOG/TKOG", "no join key added");
    }

    #[test]
    fn conflicts_are_reported_not_guessed() {
        let mut book = book(&[("STPH*", "reserved (a command)")]);
        let p = pins(&[
            ("STPH*", "word", Source::Added),
            ("KAT", "cat", Source::Added),
            ("KA*T", "cat", Source::Added),
            ("TKOG", "dog", Source::Added),
            ("TKOG", "dog", Source::Private),
        ]);
        let mut p2 = p;
        // the same stroke spelt two ways, two texts
        p2.entries.push(Pin { key: "PWAT".to_owned(), text: "bat".to_owned(), source: Source::Added });
        p2.entries.push(Pin { key: "PW-AT".to_owned(), text: "batt".to_owned(), source: Source::Added });
        let placed = place(rules(), &p2, &|_| true, &mut book);
        let conflicts = placed.report.conflicts.join("\n");
        assert!(conflicts.contains("reserves for reserved (a command)"), "{conflicts}");
        assert!(conflicts.contains("private entry"), "{conflicts}");
        assert!(conflicts.contains("\"bat\" and \"batt\""), "{conflicts}");
        assert_eq!(placed.report.conflicts.len(), 3, "{conflicts}");
        // a word may have two preferred outlines; the private one and the clash are reserved
        let preferred: Vec<&str> = placed.report.preferred.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(preferred, ["cat", "cat"]);
        assert_eq!(book.taken.get("TKOG").map(String::as_str), Some("a private entry"));
        assert_eq!(book.taken.get("PWAT").map(String::as_str), Some("your added entries"));
        assert_eq!(book.taken.get("STPH*").map(String::as_str), Some("reserved (a command)"));
    }

    #[test]
    fn the_hash_follows_the_entries() {
        let a = pins(&[("KAT", "cat", Source::Added)]);
        let b = pins(&[("KAT", "cot", Source::Added)]);
        let c = pins(&[("KAT", "cat", Source::Private)]);
        assert_eq!(a.hash(), pins(&[("KAT", "cat", Source::Added)]).hash());
        assert_ne!(a.hash(), b.hash());
        assert_ne!(a.hash(), c.hash());
        assert_ne!(a.hash(), Pins::default().hash());
    }
}
