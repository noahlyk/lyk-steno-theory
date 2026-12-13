//! `lyk study` and the report `lyk deploy` prints: what a new build changes against the dictionary
//! deployed last, in a few lines (counts and a few words), and whether it would fail a quality bar.
//!
//! Also the deploy cache: a build is keyed by a hash of everything that decides its bytes (this
//! binary's source hash, the person's entries, the word count, a briefs or rules file given, the
//! data folder's files), written beside the built dictionary ([`BUILD_KEY`]); a deploy whose key
//! matches skips the build. After a deploy, what was deployed is kept as a snapshot ([`SNAPSHOT`]
//! in the out folder: each word's outline and the quality numbers), the "before" of the next report.
//! See `site/reference/added-entries.json`.

use crate::analysis::Setup;
use crate::generate::pins::{self, FNV_OFFSET, fnv};
use crate::generate::{Entry, cheapest, cheapest_deployed};
use crate::num::ToF64;
use crate::stroke::{Stroke, render_outline};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The build key's file, beside the built dictionary. `build` removes it; `deploy` writes it.
pub const BUILD_KEY: &str = ".lyk-build-key";
/// The snapshot of the last deploy, in the out folder.
pub const SNAPSHOT: &str = "deployed.json";
/// How many examples a line of the report shows.
const EXAMPLES: usize = 6;
/// A word practised at least this often (typeladder's `attempts`) is a drilled word.
pub const DRILLED: u64 = 20;

/// The quote corpus test's source: its passages, books and bars are read from it, so the report
/// holds the theory to exactly the numbers `cargo test` does.
const QUOTE_CORPUS: &str = include_str!("quote_corpus.rs");

/// Everything that decides a build's bytes, hashed.
pub fn build_key(pins: &pins::Pins, common: usize, files: &[Option<&Path>], data: &Path) -> String {
    let mut hash = fnv(FNV_OFFSET, crate::version::SOURCE_HASH.as_bytes());
    hash = fnv(hash, &pins.hash().to_le_bytes());
    hash = fnv(hash, &common.to_le_bytes());
    for file in files {
        hash = fnv(hash, file.and_then(|f| std::fs::read(f).ok()).unwrap_or_default().as_slice());
        hash = fnv(hash, b"\x1f");
    }
    let mut found = Vec::new();
    manifest(data, data, &mut found);
    found.sort();
    for line in found {
        hash = fnv(hash, line.as_bytes());
    }
    format!("{hash:016x}")
}

/// Each regular file under `dir` (symbolic links below the top are not followed: the data folder
/// can hold a loop) as `path size mtime`.
fn manifest(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let Ok(meta) = entry.path().symlink_metadata() else { continue };
        if meta.is_dir() {
            manifest(root, &entry.path(), out);
        } else if meta.is_file() {
            let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
            out.push(format!("{name} {} {mtime}\n", meta.len()));
        }
    }
}

/// Whether the build in `out` was made with `key`.
pub fn cached(out: &Path, key: &str) -> bool {
    crate::built::exists(out) && std::fs::read_to_string(out.join(BUILD_KEY)).is_ok_and(|k| k.trim() == key)
}

/// Record that the build in `out` was made with `key`.
pub fn mark(out: &Path, key: &str) -> Result<()> {
    std::fs::write(out.join(BUILD_KEY), format!("{key}\n")).with_context(|| out.join(BUILD_KEY).display().to_string())
}

// ---- quality: the quote corpus test's numbers ----

/// What the quote corpus test holds the theory to, against Plover then Lapwing, in percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    passage_win: [f64; 2],
    word_fewer_keys: [f64; 2],
    word_more_keys_max: [f64; 2],
    savings: [f64; 2],
}

/// The bar named `name` in the quote corpus test's source.
fn bar(name: &str) -> Option<Bar> {
    let start = QUOTE_CORPUS.find(&format!("const {name}: Bar = Bar {{"))?;
    let block = &QUOTE_CORPUS[start..];
    let block = &block[..block.find("};")?];
    let field = |key: &str| -> Option<[f64; 2]> {
        let line = block.lines().find(|l| l.trim_start().starts_with(&format!("{key}:")))?;
        let inside = line.split_once('[')?.1.split_once(']')?.0;
        let mut numbers = inside.split(',').map(|n| n.trim().parse::<f64>());
        Some([numbers.next()?.ok()?, numbers.next()?.ok()?])
    };
    Some(Bar { passage_win: field("passage_win")?, word_fewer_keys: field("word_fewer_keys")?, word_more_keys_max: field("word_more_keys_max")?, savings: field("savings")? })
}

/// The hand-picked passages of the quote corpus test.
fn hand_picked() -> Vec<String> {
    let Some(start) = QUOTE_CORPUS.find("const PASSAGES: &[&str] = &[") else { return Vec::new() };
    QUOTE_CORPUS[start..]
        .lines()
        .skip(1)
        .take_while(|l| l.trim() != "];")
        .filter_map(|l| serde_json::from_str::<String>(l.trim().trim_end_matches(',')).ok())
        .collect()
}

/// The Gutenberg passages the quote corpus test extracts, from the books in `data`; empty when
/// they were not fetched.
fn extracted(data: &Path) -> Vec<String> {
    let books: Vec<&str> = QUOTE_CORPUS
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"data/corpus/").and_then(|r| r.strip_suffix("\",")))
        .collect();
    let target = QUOTE_CORPUS
        .lines()
        .find_map(|l| l.trim().strip_prefix("const EXTRACTED_TARGET: usize = ").and_then(|r| r.strip_suffix(';')))
        .and_then(|n| n.replace('_', "").parse().ok())
        .unwrap_or(400);
    let mut all = Vec::new();
    for book in books {
        let Ok(raw) = std::fs::read_to_string(data.join("corpus").join(book)) else { return Vec::new() };
        all.extend(crate::corpus_extract::extract(&raw));
    }
    crate::corpus_extract::sample(&all, target)
}

/// One corpus's numbers: against Plover then Lapwing, the share of passages lyk wins, of words it
/// takes fewer keys on and more keys on, and how much cheaper its key total is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    pub passage_win: [f64; 2],
    pub word_fewer_keys: [f64; 2],
    pub word_more_keys: [f64; 2],
    pub savings: [f64; 2],
}

fn pct(n: u32, of: u32) -> f64 {
    if of == 0 { 0.0 } else { f64::from(n) * 100.0 / f64::from(of) }
}

/// The quote corpus test's scoring of `passages` (`quote_corpus::score`, without the phrase walk).
fn score(setup: &Setup, lyk: &HashMap<&str, &[Stroke]>, passages: &[String]) -> Quality {
    let (mut passages_n, mut words) = (0u32, 0u32);
    let (mut wins, mut fewer, mut more) = ([0u32; 2], [0u32; 2], [0u32; 2]);
    let (mut ours_total, mut theirs_total) = ([0u64; 2], [0u64; 2]);
    for passage in passages {
        let (mut ours, mut theirs) = ([0u64; 2], [0u64; 2]);
        for row in crate::quote::rows_for(setup, lyk, passage) {
            words += 1;
            let Some((_, ok)) = crate::quote::cost(&row.lyk) else { continue };
            for (i, gold) in [&row.plover, &row.lapwing].into_iter().enumerate() {
                if let Some((_, gk)) = crate::quote::cost(gold) {
                    ours[i] += u64::from(ok);
                    theirs[i] += u64::from(gk);
                    match ok.cmp(&gk) {
                        std::cmp::Ordering::Less => fewer[i] += 1,
                        std::cmp::Ordering::Greater => more[i] += 1,
                        std::cmp::Ordering::Equal => {}
                    }
                }
            }
        }
        passages_n += 1;
        for i in 0..2 {
            if ours[i] < theirs[i] {
                wins[i] += 1;
            }
            ours_total[i] += ours[i];
            theirs_total[i] += theirs[i];
        }
    }
    let saving = |i: usize| if theirs_total[i] == 0 { 0.0 } else { (theirs_total[i].to_f64() - ours_total[i].to_f64()) * 100.0 / theirs_total[i].to_f64() };
    Quality {
        passage_win: [pct(wins[0], passages_n), pct(wins[1], passages_n)],
        word_fewer_keys: [pct(fewer[0], words), pct(fewer[1], words)],
        word_more_keys: [pct(more[0], words), pct(more[1], words)],
        savings: [saving(0), saving(1)],
    }
}

/// The bars `quality` fails, in plain words.
fn failures(name: &str, quality: &Quality, bar: &Bar) -> Vec<String> {
    let mut out = Vec::new();
    for (i, theory) in ["Plover", "Lapwing"].into_iter().enumerate() {
        let mut check = |ok: bool, what: String| {
            if !ok {
                out.push(format!("{name}: {what} ({theory})"));
            }
        };
        check(quality.passage_win[i] >= bar.passage_win[i], format!("passages won {:.1}% < {}%", quality.passage_win[i], bar.passage_win[i]));
        check(quality.word_fewer_keys[i] >= bar.word_fewer_keys[i], format!("words with fewer keys {:.1}% < {}%", quality.word_fewer_keys[i], bar.word_fewer_keys[i]));
        check(quality.word_more_keys[i] <= bar.word_more_keys_max[i], format!("words with more keys {:.2}% > {}%", quality.word_more_keys[i], bar.word_more_keys_max[i]));
        check(quality.savings[i] >= bar.savings[i], format!("savings {:.2}% < {}%", quality.savings[i], bar.savings[i]));
    }
    out
}

/// The two corpora's numbers for a dictionary: hand-picked, then Gutenberg (absent when the books
/// were not fetched).
fn qualities(setup: &Setup, entries: &[Entry], data: &Path) -> Vec<(String, Quality)> {
    let lyk = cheapest(entries);
    let mut out = vec![("100 passages".to_owned(), score(setup, &lyk, &hand_picked()))];
    let books = extracted(data);
    if !books.is_empty() {
        out.push(("Gutenberg".to_owned(), score(setup, &lyk, &books)));
    }
    out
}

// ---- what is deployed ----

/// What was deployed: each word's outline (raw), and the quality numbers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub key: String,
    pub main: BTreeMap<String, String>,
    pub quality: Vec<(String, Quality)>,
    /// Whether it was read from the live folder (no backups: the quality numbers are close, not exact)
    #[serde(default)]
    pub from_live: bool,
}

impl Snapshot {
    fn of(key: &str, entries: &[Entry], quality: Vec<(String, Quality)>) -> Self {
        let main = cheapest_deployed(entries)
            .into_iter()
            .filter(|(_, o)| !o.is_empty())
            .map(|(w, o)| (w.to_owned(), render_outline(o)))
            .collect();
        Self { key: key.to_owned(), main, quality, from_live: false }
    }

    /// The last deploy's snapshot in `out_dir`, else what the live folder `live` holds.
    pub fn before(out_dir: &Path, live: &Path, setup: &Setup, data: &Path) -> Option<Self> {
        if let Some(snapshot) = std::fs::read_to_string(out_dir.join(SNAPSHOT)).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            return Some(snapshot);
        }
        let entries = Some(crate::built::load_deployed(live)).filter(|e| !e.is_empty())?;
        let quality = qualities(setup, &entries, data);
        let mut snapshot = Self::of("", &entries, quality);
        snapshot.from_live = true;
        Some(snapshot)
    }

    pub fn save(&self, out_dir: &Path) -> Result<()> {
        let path = out_dir.join(SNAPSHOT);
        std::fs::write(&path, serde_json::to_string(self)?).with_context(|| path.display().to_string())
    }
}

/// The words typeladder says were practised at least [`DRILLED`] times: `LYK_VOCAB`, else
/// `$XDG_STATE_HOME/typeladder/vocab.json`, else `~/.local/state/typeladder/vocab.json`. Read only.
pub fn drilled() -> Vec<String> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let Some(path) = var("LYK_VOCAB")
        .or_else(|| var("XDG_STATE_HOME").map(|s| s.join("typeladder/vocab.json")))
        .or_else(|| var("HOME").map(|h| h.join(".local/state/typeladder/vocab.json")))
    else {
        return Vec::new();
    };
    let Some(json) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return Vec::new() };
    let mut words: Vec<String> = json
        .get("words")
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, v)| v.get("attempts").and_then(serde_json::Value::as_u64).unwrap_or(0) >= DRILLED)
        .map(|(w, _)| w.to_lowercase())
        .collect();
    words.sort();
    words
}

/// The study: the new build in `out` against `before`.
pub struct Study {
    pub after: Snapshot,
    pub text: String,
    /// Bars the new build fails
    pub failing: Vec<String>,
    /// Entries of the person's that do not type their text in the new build: must be none
    pub lost: Vec<String>,
}

/// Raw outline as a person reads it.
fn shown(raw: &str) -> String {
    crate::notation::shorten(raw)
}

fn examples(items: &[String]) -> String {
    let mut text = items.iter().take(EXAMPLES).cloned().collect::<Vec<_>>().join(", ");
    if items.len() > EXAMPLES {
        let _ = write!(text, " (+{} more)", items.len() - EXAMPLES);
    }
    text
}

/// Each of the person's entries that does not type its text in the build (`index`: outline to
/// text), and how many added and private entries there are.
fn check_entries(setup: &Setup, pins: &pins::Pins, report: &pins::Report, index: &HashMap<String, &str>) -> (Vec<String>, usize, usize) {
    let mut lost = Vec::new();
    let (mut added, mut private) = (0, 0);
    for pin in &pins.entries {
        if pin.source == pins::Source::Private {
            private += 1;
        } else {
            added += 1;
        }
        let Some(outline) = pins.parse(&setup.rules, &pin.key) else { continue };
        let outline = render_outline(&outline);
        let preferred = pin.source == pins::Source::Added && report.preferred.iter().any(|(w, k)| *w == pin.text && *k == pin.key);
        match index.get(&outline) {
            // A preferred word's outline must type it; any other entry's must be no generated entry's
            Some(word) if preferred && *word == pin.text => {}
            None if !preferred => {}
            Some(word) if !preferred => lost.push(format!("{} is your {}, but the build gives it to {word:?}", shown(&outline), if pin.source == pins::Source::Private { "private entry" } else { "entry" })),
            _ => lost.push(format!("{} ({:?}) is missing from the build", pin.key, pin.text)),
        }
    }
    (lost, added, private)
}

/// Compare the build in `out` with `before`, the person's entries in `entries_pins` placed as the
/// build's report says.
pub fn study(setup: &Setup, out: &Path, key: &str, pins: &pins::Pins, before: Option<&Snapshot>, drilled: &[String], data: &Path) -> Result<Study> {
    let entries = crate::built::load_with(out, crate::built::notation_of(out).as_ref())?;
    let quality = qualities(setup, &entries, data);
    let after = Snapshot::of(key, &entries, quality);
    let report: pins::Report = std::fs::read_to_string(out.join(pins::REPORT_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut text = String::new();

    // The person's entries, and whether each still types its text
    let index: HashMap<String, &str> = entries.iter().map(|e| (render_outline(&e.outline), e.word.as_str())).collect();
    let (lost, added, private) = check_entries(setup, pins, &report, &index);
    let _ = writeln!(
        text,
        "your entries: {added} in rules/added.json ({} preferred outlines, {} reserved), {private} private (reserved only); lost: {}",
        report.preferred.len(),
        report.reserved,
        lost.len()
    );
    for line in &lost {
        let _ = writeln!(text, "  LOST {line}");
    }
    if !report.conflicts.is_empty() {
        let _ = writeln!(text, "needs your decision ({}):", report.conflicts.len());
        for line in &report.conflicts {
            let _ = writeln!(text, "  {line}");
        }
    }

    // What changed against the last deploy
    let Some(before) = before else {
        let _ = writeln!(text, "no earlier deploy to compare with");
        let failing = failing(&after.quality);
        return Ok(Study { after, text, failing, lost });
    };
    let preferred_words: HashMap<&str, &str> = report.preferred.iter().map(|(w, k)| (w.as_str(), k.as_str())).collect();
    let pinned_texts: HashMap<String, String> = pins
        .entries
        .iter()
        .filter_map(|p| Some((render_outline(&pins.parse(&setup.rules, &p.key)?), if p.source == pins::Source::Private { "a private entry".to_owned() } else { format!("{:?}", p.text) })))
        .collect();
    let (mut yours, mut displaced, mut others, mut gone) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (word, old) in &before.main {
        match after.main.get(word) {
            Some(new) if new == old => {}
            Some(new) if preferred_words.contains_key(word.as_str()) => {
                let kept = if index.get(old).is_some_and(|w| w == word) { "kept as another way in" } else { "now another word's" };
                yours.push(format!("{word} {} (was {}, {kept})", shown(new), shown(old)));
            }
            Some(new) => {
                let line = format!("{word} {} → {}", shown(old), shown(new));
                match pinned_texts.get(old) {
                    Some(by) => displaced.push(format!("{line} (was under {by})")),
                    None => others.push(line),
                }
            }
            None => gone.push(word.clone()),
        }
    }
    for (word, new) in &after.main {
        if preferred_words.contains_key(word.as_str()) && !before.main.contains_key(word) {
            yours.push(format!("{word} {} (new)", shown(new)));
        }
    }
    let changed = yours.len() + displaced.len() + others.len();
    let _ = writeln!(text, "changed outlines against the last deploy: {changed} ({} yours, {} moved off your strokes, {} knock-on); words with no outline now: {}", yours.len(), displaced.len(), others.len(), gone.len());
    if !yours.is_empty() {
        let _ = writeln!(text, "  yours: {}", examples(&yours));
    }
    if !displaced.is_empty() {
        let _ = writeln!(text, "  moved: {}", examples(&displaced));
    }
    if !others.is_empty() {
        let _ = writeln!(text, "  knock-on: {}", examples(&others));
    }
    if !gone.is_empty() {
        let _ = writeln!(text, "  no outline now: {}", examples(&gone));
    }
    let moved_drilled: Vec<String> = drilled
        .iter()
        .filter_map(|w| {
            let (old, new) = (before.main.get(w)?, after.main.get(w));
            (new != Some(old)).then(|| format!("{w} {} → {}", shown(old), new.map_or_else(|| "nothing".to_owned(), |n| shown(n))))
        })
        .collect();
    let _ = writeln!(text, "drilled words (typeladder, {DRILLED}+ attempts) with a new outline: {}{}", moved_drilled.len(), if moved_drilled.is_empty() { String::new() } else { format!(": {}", examples(&moved_drilled)) });

    // Quality, before and after
    for (name, new) in &after.quality {
        let old = before.quality.iter().find(|(n, _)| n == name).map(|(_, q)| q);
        let pair = |o: Option<f64>, n: f64| o.map_or_else(|| format!("{n:.2}%"), |o| if (o - n).abs() < 0.005 { format!("{n:.2}%") } else { format!("{o:.2}→{n:.2}%") });
        let _ = writeln!(
            text,
            "quality, {name}: words over Plover's keys {}, under {}; savings vs Plover {}, vs Lapwing {}",
            pair(old.map(|q| q.word_more_keys[0]), new.word_more_keys[0]),
            pair(old.map(|q| q.word_fewer_keys[0]), new.word_fewer_keys[0]),
            pair(old.map(|q| q.savings[0]), new.savings[0]),
            pair(old.map(|q| q.savings[1]), new.savings[1]),
        );
    }
    if before.from_live {
        let _ = writeln!(text, "  (before: read from the live folder, which has no backups: close, not exact)");
    }
    let failing = failing(&after.quality);
    Ok(Study { after, text, failing, lost })
}

/// The bars the numbers fail, as the quote corpus test words them.
fn failing(quality: &[(String, Quality)]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, q) in quality {
        let which = if name == "Gutenberg" { "EXTRACTED" } else { "HAND_PICKED" };
        if let Some(bar) = bar(which) {
            out.extend(failures(name, q, &bar));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quote_corpus_bars_and_passages_are_read_from_its_source() {
        let hand = bar("HAND_PICKED").expect("HAND_PICKED parses");
        let books = bar("EXTRACTED").expect("EXTRACTED parses");
        assert!(hand.passage_win[0] > 50.0 && books.savings[1] > 1.0, "{hand:?} {books:?}");
        let passages = hand_picked();
        assert!(passages.len() >= 100, "{}", passages.len());
        assert!(passages[0].starts_with("Four score"), "{}", passages[0]);
    }

    #[test]
    fn a_number_under_its_bar_fails_and_over_it_passes() {
        let bar = bar("HAND_PICKED").unwrap();
        let good = Quality { passage_win: [100.0; 2], word_fewer_keys: [100.0; 2], word_more_keys: [0.0; 2], savings: [100.0; 2] };
        assert_eq!(failures("x", &good, &bar), Vec::<String>::new());
        let bad = Quality { word_more_keys: [50.0, 0.0], ..good };
        let failed = failures("x", &bad, &bar);
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert!(failed[0].contains("more keys") && failed[0].contains("Plover"), "{failed:?}");
    }

    #[test]
    fn the_build_key_follows_its_inputs_and_only_them() {
        let dir = crate::test_dir::TestDir::new("lyk-study-key");
        std::fs::write(dir.join("a.txt"), "1").unwrap();
        let none = pins::Pins::default();
        let key = build_key(&none, 100, &[None], &dir);
        assert_eq!(key, build_key(&none, 100, &[None], &dir), "the same inputs, the same key");
        assert_ne!(key, build_key(&none, 99, &[None], &dir));
        let some = pins::Pins { entries: vec![pins::Pin { key: "KAT".into(), text: "cat".into(), source: pins::Source::Added }], notation: None };
        assert_ne!(key, build_key(&some, 100, &[None], &dir));
        std::fs::write(dir.join("a.txt"), "22").unwrap();
        assert_ne!(key, build_key(&none, 100, &[None], &dir), "a data file changed");
        // the cache: hit only with the words file and the same key
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        mark(&out, "abc").unwrap();
        assert!(!cached(&out, "abc"), "no build there");
        std::fs::write(out.join(crate::output::Role::Words.file_name()), "{}").unwrap();
        assert!(cached(&out, "abc"));
        assert!(!cached(&out, "abd"));
    }
}
