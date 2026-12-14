//! Putting the dictionary together: fixed entries first, then every word's primary settled at
//! once, then every other way in, each only where nobody holds the text. See [`generate`] for the
//! order and `site/reference/collisions.json` for why.

mod backup;
mod candidates;
mod fill;
pub mod invent;
pub mod pins;
mod report;
mod settle;
mod solver;
pub mod split;
pub mod weak;
#[cfg(test)]
mod faithful_tests;
#[cfg(test)]
mod tests;

pub use candidates::{Candidate, STROKE_WEIGHT, candidate_cost, enumerate_candidates};
pub use backup::print_paths;
pub use report::build;

use crate::analysis::Setup;
use crate::rules::Step;
use crate::ergonomics;
use crate::stroke::{Stroke, parse_outline, render_outline};
use anyhow::{Context, Result};
use candidates::{enumerate_in_parallel, ranked_words, rules_texts};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const BUILT_IN_BRIEFS: &str = include_str!("../../rules/briefs.toml");

/// The outlines the person typing has memorized (`rules/memorized.toml`): fixed before everything
/// else, never moved. See [`Memorized`].
const BUILT_IN_MEMORIZED: &str = include_str!("../../rules/memorized.toml");

/// How much less a memorized word bids for any *other* stroke: its frequency weight is divided by
/// this in the settling solve, so its other outlines (`THAP` beside the memorized `ÞAN` for
/// "than") are typo protection that every word with a real use for the stroke outbids (even "the",
/// said some 25 million times, then bids like a word said 25 times), and stay only where nobody
/// else wants them. A weight, not a ban: with nobody else bidding, the word
/// still gets its cheapest free stroke.
pub const MEMORIZED_WEIGHT_DIVISOR: u64 = 1_000_000;

const BUILT_IN_SUFFIXES: &str = include_str!("../../rules/suffixes.toml");

/// Every stroke that isn't a word at all: the commands, punctuation, and fingerspelling/OS-key
/// dictionaries deployed alongside the generated dictionary in a real keymux config. These load
/// at *higher* priority than the generated words there, so a word that happens to land on the
/// same stroke as one of these is never reachable — a real stroke, that was never a bug in the
/// deployed config, just unknown to the generator. Reserved the same way a brief's outline is
/// (see `generate`), so the collision can't resurface on the next regeneration.
const RESERVED: &[(&str, &str, &str)] = &[
    ("a command", "commands.json", include_str!("../../rules/reserved/commands.json")),
    ("a punctuation mark", "punctuation.json", include_str!("../../rules/reserved/punctuation.json")),
    ("a fingerspelled letter or OS shortcut", "emilys-modifiers.json", include_str!("../../rules/reserved/emilys-modifiers.json")),
];

#[derive(Deserialize, Default)]
pub struct Briefs {
    /// Vestigial since the solver replaced `best_brief`: every word's own gold-brief candidates
    /// now compete on cost regardless of rank, so there is no "window" left to size (see
    /// `enumerate_candidates`). Kept parseable so `rules/briefs.toml`'s own header does not need
    /// editing just to stop meaning anything; `#[allow(dead_code)]` is honest about that, not a
    /// bug to fix by wiring it back in.
    #[allow(dead_code)]
    #[serde(default)]
    count: usize,
    /// Vestigial for the same reason: a word with no `[word]` entry now merges *both* gold
    /// dictionaries unconditionally (see `enumerate_candidates`'s own doc) rather than trying one
    /// default source first.
    #[allow(dead_code)]
    #[serde(default = "plover")]
    default: String,
    /// Per word: a literal outline (forces exactly one candidate, never reopened to competition)
    /// or `"plover"`/`"lapwing"` (narrows which gold dictionary this word's own brief candidates
    /// come from, still fully competing on cost). See `enumerate_candidates`.
    #[serde(default)]
    word: HashMap<String, String>,
    /// `rules/memorized.toml`, loaded beside whichever briefs file is used.
    #[serde(skip)]
    pub memorized: Memorized,
    /// The person's own entries (`rules/added.json`, and at deploy the private `00-user.json`):
    /// preferred outlines and reserved strokes, see [`pins`].
    #[serde(skip)]
    pub pins: pins::Pins,
}

/// `rules/memorized.toml`: per word, the outlines the person typing has drilled into muscle memory.
/// They outrank every brief and every generated outline: fixed before any other word competes, the
/// cheapest of them always the word's own outline (see [`priority`]), and the word's other outlines only
/// bid for strokes at [`MEMORIZED_WEIGHT_DIVISOR`] less weight, and the one it settles on is filed as
/// an extra, never a second primary.
#[derive(Deserialize, Default)]
pub struct Memorized {
    #[serde(default)]
    pub word: BTreeMap<String, Vec<String>>,
}

impl Memorized {
    pub fn built_in() -> Result<Self> {
        let memorized: Self = toml::from_str(BUILT_IN_MEMORIZED).context("rules/memorized.toml")?;
        // The generator's words are lowercase ("i'm"; `written` capitalizes on the way out), so a
        // capitalized key would be a second, unrelated word.
        if let Some(word) = memorized.word.keys().find(|w| w.chars().any(char::is_uppercase)) {
            anyhow::bail!("rules/memorized.toml lists {word:?}: write the word in lowercase, as the dictionary keys it");
        }
        Ok(memorized)
    }

    pub fn contains(&self, word: &str) -> bool {
        self.word.contains_key(word)
    }
}

fn plover() -> String {
    "plover".into()
}

impl Briefs {
    /// The briefs in `path`, or the built-in `rules/briefs.toml` when there is none.
    pub fn from_path(path: Option<&Path>) -> Result<Self> {
        path.map_or_else(Self::built_in, Self::load)
    }

    pub fn built_in() -> Result<Self> {
        let mut briefs: Self = toml::from_str(BUILT_IN_BRIEFS)?;
        briefs.memorized = Memorized::built_in()?;
        briefs.pins = pins::Pins::built_in()?;
        Ok(briefs)
    }

    /// No briefs at all: every word's candidates compete as if `rules/briefs.toml` were empty.
    pub fn none() -> Self {
        toml::from_str("").expect("an empty briefs file parses")
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        let mut briefs: Self = toml::from_str(&text)?;
        briefs.memorized = Memorized::built_in()?;
        briefs.pins = pins::Pins::built_in()?;
        Ok(briefs)
    }

    /// Whether `word` is set to a literal outline, not just to a `"plover"`/`"lapwing"` source. A
    /// memorized word's brief is ignored: its memorized outline is its outline.
    fn is_literal(&self, word: &str) -> bool {
        !self.memorized.contains(word) && self.word.get(word).is_some_and(|s| s != "plover" && s != "lapwing")
    }
}

/// How a dictionary entry came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// A standalone suffix: a continuation stroke that stands for it on its own, not folded onto
    /// any particular word (see `rules/suffixes.toml`)
    Suffix,
    /// An outline from `rules/memorized.toml`: the person typing's own, fixed first, never moved,
    /// and always its word's outline (see [`priority`])
    Memorized,
    /// A preferred outline: the person's own entry for a word (`rules/added.json`), placed before
    /// any word settles and always its word's outline unless the word is memorized, but not a
    /// lock: the word keeps its other outlines (see [`pins`])
    Preferred,
    Brief,
    Rules,
    /// A long word written shorter by one of the shortening steps
    Short(Step),
    /// The spelling told it from a word that sounds the same
    Spelling,
    /// Another pronunciation of a word
    Alternate,
    /// The same candidate with its last stroke's `-Z` respelled `-S`, offered wherever the word's
    /// own spelling ends in a literal `s` that is not its "-s" ending (`generate` drops it for a
    /// family member through "-s") - competes on equal footing with the `-Z` form it was copied
    /// from, unlike [`Origin::Alternate`] (see [`enumerate_candidates`])
    Voicing,
    /// The ladder step that settled a clash: 1 is the star on the first stroke
    Ladder(u8),
    /// Composed from one or two already-placed words' own outlines: a stem plus a bare
    /// continuation stroke for a reduced trailing syllable, a leading consonant folded onto
    /// another word's first stroke, or two whole words back to back — struck on top of however
    /// each piece is actually briefed or folded, so a learner who knows the pieces can always
    /// reach the word that way too (see the backup-entry pass in [`generate`]).
    Backup,
    /// A family member's root's own settled outline with the member's endings' keys added
    /// (`build` `PWHR` -> `builds` `PWHRZ`), offered after a first settling pass so a family can
    /// share one shape - see `family_offers` and `site/reference/syllables.json`. Competes on cost like any
    /// other candidate.
    Family,
    /// Two already-placed words' own settled single-stroke *primaries*, merged into one new,
    /// previously-unclaimed stroke when their key-bitmasks are disjoint — a real 2-strokes-to-1
    /// compression for a common bigram (`setup.bigrams`), not a cosmetic one. The entry's `word`
    /// field holds the two-word phrase text ("of the"), never a real single word competing for
    /// anything. Never a stem a continuation stroke can follow — see `single_stroke_stems`'s own
    /// exclusion filter and `site/reference/phrases.json`, which this whole mechanism is documented in.
    Phrase,
    /// A phrase the phrasing grammar writes (starter + auxiliary + verb, one stroke): `i was`,
    /// `they wouldn't`. Its stroke is made of its parts' keys, not of any word's stroke. Placed
    /// before the merged pairs and never taken by them (see `crate::phrases::grammar`).
    Grammar,
    /// Another single-stroke way to write a word, added last of all: a candidate (a gold brief,
    /// the plain rules reading, a spelling variant, an `-S` respelling, a family shape) that lost
    /// its word's primary slot but whose stroke nobody else ended up needing. It never takes a
    /// stroke from anything and never becomes the outline `cheapest` reports - see
    /// `site/reference/briefs.json`.
    Extra,
    /// The vowel key's outline (`ə` + the rest of the word, `attack` `əTAK`), made the word's
    /// own outline because the one it had was a `*` dodge, cost more, or hid the first vowel (a
    /// brief or a shortening step's outline), or because its family's stem has one: outranks every origin but
    /// [`Origin::Memorized`], and the dodge stays where it was as another way in. See
    /// [`weak`] and `site/reference/vowel-key.json`.
    Weak,
    /// The vowel key's outline for any other word that starts with a vowel: another way
    /// in beside the word's own outline, ranked like [`Origin::Alternate`].
    WeakAlternate,
}

pub struct Entry {
    pub word: String,
    pub outline: Vec<Stroke>,
    pub origin: Origin,
}

pub struct Generated {
    pub entries: Vec<Entry>,
    pub unresolved: Vec<String>,
    /// A backup entry (see [`Origin::Backup`]) whose composed outline another entry already had.
    pub backup_skipped: usize,
    /// A word whose own plain-rules outline costs less than its actual entry, and is sitting
    /// completely unclaimed: a regression guard, not something expected to ever hold more than a
    /// handful of words (see where it is built in [`generate`]).
    pub stranded: Vec<String>,
    /// How many words survived fixed-point peeling still holding more than one live candidate -
    /// the real input `solve_contested` ran over. The whole algorithm choice (successive shortest
    /// augmenting paths over this subgraph, not dense Hungarian over the full dictionary) rests on
    /// this staying small; see `quality::the_contested_set_after_peeling_stays_small`.
    pub contested: usize,
    /// How many [`Origin::Phrase`] entries the phrase-briefing pass actually committed - see
    /// `site/reference/phrases.json`.
    pub phrases_added: usize,
    /// A phrase candidate that lost its merged stroke, either to something `taken` already held
    /// or to another eligible bigram this same pass arbitrated away (see `arbitrate_phrase_round`).
    pub phrases_skipped: usize,
    /// Of the phrase entries added, how many took their stroke from a rarer word.
    pub phrases_displaced: usize,
    /// What the phrasing grammar's placement did (see [`crate::phrases::grammar::Placed`])
    pub grammar: crate::phrases::grammar::Placed,
    /// What the placement of the grammar's question forms did
    pub questions: crate::phrases::grammar::Placed,
    /// How many [`Origin::Extra`] entries were added after everything else.
    pub extras_added: usize,
    /// What the vowel key's pass did (see [`weak::Placed`])
    pub weak: weak::Placed,
    /// What placing the person's own entries did (see [`pins`])
    pub pins: pins::Report,
    /// Every word that is another word plus a regular ending, by word - see `crate::family`.
    pub links: HashMap<String, crate::family::Link>,
    /// Every word that is a prefix plus another word, by word - see `crate::family`.
    pub prefix_links: HashMap<String, crate::family::PrefixLink>,
    /// Each entry's recorded split, by its text: which keys wrote which sound ([`split::record`]);
    /// the backups' are composed by `crate::notation`
    pub splits: HashMap<String, crate::rules::Split>,
}

const KEY_WEIGHT: u32 = 1_000;

/// How much cheaper a family-shaped candidate (`Origin::Family`) counts than its raw cost: two
/// keys, so a member takes its root's shape (`building` `PWHR-G`, not Plover's `PW-LG`) unless
/// that costs more than two extra keys. See `site/reference/syllables.json`.
pub const FAMILY_DISCOUNT: u32 = 2_000;

/// How much cheaper a *pr-* word's `pr` outline (`Origin::Short(Step::Pr)`) counts than its raw
/// cost in the settling solve: six keys, more than its other one-stroke outlines save, so the word
/// takes the one shape its family follows (`protect` PREBGT, `protection` PREBGS) wherever that
/// stroke is free. See `site/reference/pr-words.json`.
pub const PR_DISCOUNT: u32 = 6_000;

/// The discount an entry of `origin` settles with: [`FAMILY_DISCOUNT`] for a family shape,
/// [`PR_DISCOUNT`] for a `pr` outline, none otherwise.
#[must_use]
pub const fn discount(origin: Origin) -> u32 {
    match origin {
        Origin::Family => FAMILY_DISCOUNT,
        Origin::Short(Step::Pr) => PR_DISCOUNT,
        _ => 0,
    }
}

/// One reserved entry (a command, punctuation mark, fingerspelled letter or OS shortcut), as
/// `lookup` searches it.
pub struct Reserved {
    /// The text as the dictionary has it: `{:firstup:except=STPH*}{#Left}{^}`
    pub text: String,
    /// What `lookup` shows: the text without the `{:firstup}` (or `{:firstup:except=KEYS}`) and
    /// `{:transparent}` markers, which say how an entry repeats or joins, not what it does
    pub shown: String,
    pub outline: Vec<Stroke>,
}

/// An entry's text without keymux's `{:firstup}`, `{:firstup:except=KEYS}` and `{:transparent}`
/// markers.
// The markers are dictionary metas, not format strings.
#[allow(clippy::literal_string_with_formatting_args)]
fn strip_markers(text: &str) -> String {
    const EXCEPT: &str = "{:firstup:except=";
    let mut text = text.to_owned();
    while let Some(start) = text.find(EXCEPT) {
        let Some(len) = text[start..].find('}') else { break };
        text.replace_range(start..=start + len, "");
    }
    text.replace("{:firstup}", "").replace("{:transparent}", "")
}

/// Every entry a real keymux config gives a stroke to - commands (`{:tape:toggle}`,
/// `{#Control_L(v)}`), punctuation, fingerspelling and OS shortcuts - fewest strokes first, then
/// fewest keys. This is what `lookup` searches for anything that is not a word.
// The markers are dictionary metas, not format strings.
#[allow(clippy::literal_string_with_formatting_args)]
pub fn reserved_entries() -> Result<Vec<Reserved>> {
    let mut found = Vec::new();
    for (kind, _, json) in RESERVED {
        let table: std::collections::BTreeMap<String, String> = serde_json::from_str(json)
            .with_context(|| format!("rules/reserved: {kind} dictionary"))?;
        for (outline_text, text) in table {
            let Some(outline) = parse_outline(&outline_text) else {
                continue;
            };
            let shown = strip_markers(&text);
            let shown = if shown.is_empty() { text.clone() } else { shown };
            found.push(Reserved { text, shown, outline });
        }
    }
    found.sort_by_cached_key(|r| (r.outline.len(), keys(&r.outline), r.shown.clone()));
    Ok(found)
}

/// Every outline a real keymux config already gives to a command, a punctuation mark, or
/// fingerspelling - never available to a word, whatever the rules would have generated for it.
/// Pulled out of [`generate`] so a test can confirm the invariant it exists to guarantee (no
/// generated word ever lands on one of these) without re-deriving this list by hand.
pub fn reserved_outlines() -> Result<HashMap<String, String>> {
    let mut taken = HashMap::new();
    for (kind, file, json) in RESERVED {
        let strokes: HashMap<String, String> = serde_json::from_str(json)
            .with_context(|| format!("rules/reserved: {kind} dictionary"))?;
        for outline_text in strokes.keys() {
            let Some(outline) = parse_outline(outline_text) else {
                continue;
            };
            if !typable(&outline) {
                anyhow::bail!(
                    "{outline_text:?} (in rules/reserved/{file}) cannot be typed: the right pinky \
                     cannot press a diagonal pair (-TZ, -SD) or three of -T -S -D -Z"
                );
            }
            let text = render_outline(&outline);
            taken.entry(text).or_insert_with(|| format!("reserved ({kind})"));
        }
    }
    Ok(taken)
}


/// The starred suffix chords: each suffix of `rules/suffixes.toml` with the star on its first
/// stroke (`+*G`, `+*EUZ/+-PL`, [`crate::output::hard_suffix`]), one or two continuation strokes
/// that attach their ending exactly as written. A suffix whose plain chord already has a star is
/// not one.
fn suffix_chords() -> &'static [Vec<Stroke>] {
    static CHORDS: std::sync::OnceLock<Vec<Vec<Stroke>>> = std::sync::OnceLock::new();
    CHORDS.get_or_init(|| {
        let suffixes: BTreeMap<String, String> = toml::from_str(BUILT_IN_SUFFIXES).expect("rules/suffixes.toml parses");
        suffixes
            .keys()
            .filter_map(|text| crate::output::hard_suffix(&parse_outline(text).unwrap_or_else(|| panic!("{text:?} in rules/suffixes.toml is an outline"))))
            .collect()
    })
}

/// Whether `outline` uses a starred suffix chord as continuation strokes (anywhere after its first
/// stroke). No entry, backup or brief may: a starred chord is always a literal attach (solver
/// contract, guarantee 3), so an outline that is a stem plus one would type the stem and the
/// ending, whatever the entry says. The chords' own entries start at their first stroke and are
/// not asked.
#[must_use]
pub fn uses_suffix_chord(outline: &[Stroke]) -> bool {
    suffix_chords().iter().any(|chord| outline.get(1..).is_some_and(|rest| rest.windows(chord.len()).any(|w| w == chord.as_slice())))
}

/// The dictionary as it is built: every entry so far, which word holds each outline's text, and
/// the words nothing could be found for.
pub struct Book {
    pub entries: Vec<Entry>,
    pub taken: HashMap<String, String>,
    pub unresolved: Vec<String>,
    /// The split a pass recorded as it placed an entry, by the entry's text (see [`split`])
    pub splits: HashMap<String, crate::rules::Split>,
}

/// A point in a [`Book`] to go back to: see [`Book::reset`].
pub struct Mark {
    pub entries: usize,
    taken: HashMap<String, String>,
    unresolved: usize,
}

impl Book {
    /// Adds `outline` for `word` if its text is free and it uses no starred suffix chord; whether it
    /// was.
    pub fn claim(&mut self, word: &str, outline: Vec<Stroke>, origin: Origin) -> bool {
        let text = render_outline(&outline);
        if self.taken.contains_key(&text) || uses_suffix_chord(&outline) {
            return false;
        }
        self.place(word, outline, origin, text);
        true
    }

    /// Adds `outline` for `word`, `text` being its rendered text, which the caller knows is free.
    pub fn place(&mut self, word: &str, outline: Vec<Stroke>, origin: Origin, text: String) {
        self.taken.insert(text, word.to_owned());
        self.entries.push(Entry { word: word.to_owned(), outline, origin });
    }

    /// Adds `outline` for `word` ahead of every word: an error naming the holder if its text is not
    /// free, since a fixed entry colliding is a mistake in the rules files, not a contest.
    fn fix(&mut self, word: &str, outline: Vec<Stroke>, origin: Origin, what: &str) -> Result<()> {
        let text = render_outline(&outline);
        if let Some(holder) = self.taken.get(&text) {
            anyhow::bail!("{what} wants the outline {text:?}, which {holder:?} already has");
        }
        self.place(word, outline, origin, text);
        Ok(())
    }

    pub fn mark(&self) -> Mark {
        Mark { entries: self.entries.len(), taken: self.taken.clone(), unresolved: self.unresolved.len() }
    }

    /// Everything added since `mark` taken back out.
    pub fn reset(&mut self, mark: &Mark) {
        self.entries.truncate(mark.entries);
        self.taken.clone_from(&mark.taken);
        self.unresolved.truncate(mark.unresolved);
    }
}

/// What [`fix_own`] placed: the words left with a memorized outline, the words with a preferred
/// one, every outline text one of the person's entries holds, and the report.
struct Own {
    memorized: HashSet<String>,
    preferred: HashSet<String>,
    /// Set briefs (`rules/briefs.toml`) an entry took: their words compete
    demoted: HashSet<String>,
    report: pins::Report,
}

/// The person's own entries (see [`pins`]), then the memorized outlines (`rules/memorized.toml`)
/// but those an entry took.
fn fix_own(setup: &Setup, briefs: &Briefs, book: &mut Book) -> Result<Own> {
    let placed = pins::place(&setup.rules, &briefs.pins, &|text| pins::is_word(setup, text), book);
    let mut report = placed.report;
    let (memorized, given_up) = fix_memorized(setup, &briefs.memorized, &placed.texts, book)?;
    for (word, text) in &given_up {
        report.conflicts.push(format!(
            "rules/memorized.toml gives {word:?} the stroke {text}, which your added entry takes (yours types live): {word:?} keeps its other outlines; drop the line from memorized.toml or move your entry"
        ));
    }
    report.memorized_given_up = given_up;
    let mut demoted = HashSet::new();
    let mut literals: Vec<&String> = briefs.word.keys().filter(|w| briefs.is_literal(w) && !placed.words.contains(*w)).collect();
    literals.sort();
    for word in literals {
        let Some(mut outline) = crate::notation::parse_rules_outline(&setup.rules, &briefs.word[word]) else { continue };
        setup.rules.joined(&mut outline);
        if placed.texts.contains(&render_outline(&outline)) {
            report.conflicts.push(format!(
                "your added entry takes {:?}, the set brief of {word:?} (rules/briefs.toml): {word:?} is left to its backups until the brief moves",
                briefs.word[word]
            ));
            demoted.insert(word.clone());
        }
    }
    Ok(Own { memorized, preferred: placed.words, demoted, report })
}

/// Memorized outlines an entry took, by word.
type GivenUp = Vec<(String, String)>;

/// Every outline in `rules/memorized.toml`, fixed ahead of every brief and every generated word,
/// but one of the person's own entries holds (`pinned`, see [`pins`]): that one is given up and
/// returned. The words left with a memorized outline are returned too.
fn fix_memorized(setup: &Setup, memorized: &Memorized, pinned: &HashSet<String>, book: &mut Book) -> Result<(HashSet<String>, GivenUp)> {
    let mut kept = HashSet::new();
    let mut given_up = Vec::new();
    for (word, outlines) in &memorized.word {
        for text in outlines {
            let mut outline = crate::notation::parse_rules_outline(&setup.rules, text)
                .with_context(|| format!("{word:?}'s memorized outline {text:?} (rules/memorized.toml) does not parse"))?;
            setup.rules.joined(&mut outline);
            if pinned.contains(&render_outline(&outline)) {
                given_up.push((word.clone(), text.clone()));
                continue;
            }
            book.fix(word, outline, Origin::Memorized, &format!("{word:?}'s memorized outline {text:?} (rules/memorized.toml)"))?;
            kept.insert(word.clone());
        }
    }
    Ok((kept, given_up))
}

/// Every literal `[word]` outline from `rules/briefs.toml`, fixed in rank order. A literal word the
/// word list leaves out (no pronunciation, such as the apostrophe-less `thats`) is placed too,
/// after the listed ones.
fn fix_literals(
    setup: &Setup,
    briefs: &Briefs,
    is_literal: &dyn Fn(&str) -> bool,
    words: &[(&String, usize)],
    texts: &candidates::RulesTexts,
    book: &mut Book,
) -> Result<()> {
    let listed: HashSet<&str> = words.iter().map(|(w, _)| w.as_str()).collect();
    let mut unlisted: Vec<&String> =
        briefs.word.keys().filter(|w| is_literal(w) && !listed.contains(w.as_str())).collect();
    unlisted.sort();
    let literal_words = words.iter().map(|(w, _)| *w).filter(|w| is_literal(w)).chain(unlisted);
    for word in literal_words {
        // A listed word with no pronunciation has no candidates to enumerate, so its pinned
        // outline is taken as written, the same as for a word the list leaves out.
        let from_text = || {
            crate::notation::parse_rules_outline(&setup.rules, &briefs.word[word]).map(|mut outline| {
                setup.rules.joined(&mut outline);
                let cost = candidate_cost(&outline);
                Candidate { outline, origin: Origin::Brief, cost, split: None }
            })
        };
        let candidate = if listed.contains(word.as_str()) {
            enumerate_candidates(setup, briefs, word, texts).into_iter().next().or_else(from_text)
        } else {
            from_text()
        }
        .with_context(|| format!("{word:?}'s brief in rules/briefs.toml does not parse as an outline"))?;
        if !typable(&candidate.outline) {
            anyhow::bail!(
                "{word:?}'s brief (in rules/briefs.toml) is {:?}, which cannot be typed: the right pinky \
                 cannot press a diagonal pair (-TZ, -SD) or three of -T -S -D -Z",
                render_outline(&candidate.outline)
            );
        }
        book.fix(word, candidate.outline, candidate.origin, &format!("{word:?}'s brief (in rules/briefs.toml)"))?;
    }
    Ok(())
}

/// The whole dictionary, in the order every choice is made (see `site/reference/collisions.json`):
///
/// 1. reserved strokes (commands, punctuation, fingerspelling), the standalone suffixes, the
///    pronoun "I", the person's own entries ([`pins`]: preferred outlines and reserved strokes),
///    every memorized outline (`rules/memorized.toml`), and every literal `[word]`
///    outline from `rules/briefs.toml` (a set brief), fixed first;
/// 2. every other word's primary, settled at once over every word's candidates ([`settle`]); a
///    memorized word competes too, at [`MEMORIZED_WEIGHT_DIVISOR`] less weight, and what it settles
///    on is filed as an extra;
/// 3. other pronunciations, then the backup joins ([`backup`]), then bonus short forms, each only
///    where nobody holds the text;
/// 4. phrases (`crate::phrases`), which may take a rarer word's stroke;
/// 5. extra one-stroke entries, in whatever strokes nobody needed;
/// 6. the vowel key's outlines ([`weak`]): no other entry has the key, and every word's own
///    outline is known by then.
pub fn generate(setup: &Setup, briefs: &Briefs, common: usize) -> Result<Generated> {
    let mut book = Book { entries: Vec::new(), taken: reserved_outlines()?, unresolved: Vec::new(), splits: HashMap::new() };

    // A standalone suffix is struck on its own far more often than any one rare word wants its
    // outline, so it comes first, the same as a brief.
    let suffixes: BTreeMap<String, String> = toml::from_str(BUILT_IN_SUFFIXES)?;
    for (text, word) in &suffixes {
        let outline = parse_outline(text).with_context(|| format!("{text:?} in rules/suffixes.toml"))?;
        book.fix(word, outline, Origin::Suffix, &format!("suffix {word:?}"))?;
    }
    // The pronoun "I": the frequency list has it lowercase, and nearly all of "i"'s count is the
    // pronoun. The bare letter is not a word (fingerspelling writes it), so it can't take `AOEU`
    // from "eye". See `written` for how "i'm" and "i think" come out.
    book.fix("I", parse_outline("EU").context("\"EU\" for the pronoun \"I\"")?, Origin::Brief, "the pronoun \"I\"")?;

    let Own { memorized, preferred: placed_words, demoted, report: pin_report } = fix_own(setup, briefs, &mut book)?;
    // A memorized word bids for its other strokes at a fraction of its weight; one whose memorized
    // outlines were all given up competes like any word.
    let memorized_word = |w: &str| memorized.contains(w);
    // A word with a preferred outline competes at its full weight, and what it settles on is
    // another way in (see `pins`).
    let preferred_word = |w: &str| placed_words.contains(w) && !memorized.contains(w);

    let words = ranked_words(setup, common);
    // The texts any word's plain rules give, which a brevity candidate never takes, and the
    // one-syllable strokes' stars it pays to take (see `RulesTexts`).
    let texts = rules_texts(setup, &words);

    // A literal `[word]` outline forces exactly one candidate and is never reopened: a human
    // decision, fixed before any other word competes. A `"plover"`/`"lapwing"` entry only narrows
    // which gold dictionary the word's briefs come from, and still competes. A word with a
    // preferred outline keeps its set brief only as another way in.
    let is_literal_override = |word: &str| briefs.is_literal(word) && !placed_words.contains(word) && !demoted.contains(word);
    fix_literals(setup, briefs, &is_literal_override, &words, &texts, &mut book)?;

    // The phrasing grammar's strokes are fixed the same way, before any word settles: a word whose
    // own candidates land on a starter chord settles on its next outline. See `crate::phrases::grammar`.
    let grammar = crate::phrases::grammar::fix(setup, &mut book).map_err(anyhow::Error::msg)?;

    let competing: Vec<(&str, usize)> =
        words.iter().map(|(w, r)| (w.as_str(), *r)).filter(|(w, _)| !is_literal_override(w)).collect();
    let names: Vec<&str> = competing.iter().map(|(w, _)| *w).collect();
    let vocabulary = || words.iter().map(|(w, _)| w.as_str());
    let links = crate::family::links(&setup.pron, &setup.count, vocabulary());
    let candidates = enumerate_in_parallel(&names, |word| suffix_voicing_dropped(&links, word, enumerate_candidates(setup, briefs, word, &texts)));
    let (candidates, pr) = pr_words(candidates, &names, &memorized_word);
    // A word with no use in prose competes only with its star outlines (see `crate::prose`).
    let no_prose: Vec<bool> = names.iter().map(|w| crate::prose::no_prose_use(setup, w)).collect();
    let candidates: Vec<Vec<Candidate>> = candidates
        .into_iter()
        .zip(&no_prose)
        .map(|(list, &noise)| {
            let starred: Vec<Candidate> = list.iter().filter(|c| matches!(c.origin, Origin::Ladder(_))).cloned().collect();
            if noise && !starred.is_empty() { starred } else { list }
        })
        .collect();
    // A memorized word still competes, for typo-protection outlines beside its memorized ones, at
    // a fraction of its weight (see `MEMORIZED_WEIGHT_DIVISOR`).
    let weights: Vec<u64> = competing
        .iter()
        .map(|(w, _)| {
            let count = setup.count.get(*w).copied().unwrap_or(0).max(1);
            if memorized_word(w) { (count / MEMORIZED_WEIGHT_DIVISOR).max(1) } else { count }
        })
        .collect();
    let mut pools = settle::Pools::new(competing, candidates, common, weights, HashMap::new());
    pools.no_prose = no_prose;
    pools.pr = pr;
    pools.memorized = pools.iter().map(|(w, _)| memorized_word(w)).collect();
    pools.reserved = fill::reserved_extras(setup, &pools);

    let prefix_links = crate::family::prefix_links(&setup.pron, &setup.count, vocabulary());
    // The wider tables the backup joins use, never the primaries (see `BACKUP_ENDINGS`).
    let join_endings = crate::family::all_links(&setup.pron, &setup.count, vocabulary(), crate::family::BACKUP_ENDINGS);
    let join_prefixes =
        crate::family::prefix_links_with(&setup.pron, &setup.count, vocabulary(), crate::family::BACKUP_PREFIXES);

    let settled = settle::settle(setup, &pools, &settle::Families { links: &links, prefixes: &prefix_links }, &mut book);
    file_settled_spares(&mut book, &memorized_word, &preferred_word);
    // The strokes rare words gave up go to the commoner words' extras before anything else takes them.
    fill::extras(setup, &pools, &settled.offers, &mut book, Some(&settled.released));
    let noise: HashSet<&str> = pools.iter().zip(&pools.no_prose).filter(|(_, n)| **n).map(|((w, _), _)| w).collect();
    let prose_words: Vec<(&String, usize)> = words.iter().filter(|(w, _)| !noise.contains(w.as_str())).copied().collect();
    fill::alternates(setup, &prose_words, &mut book);
    let ranked: Vec<&str> = words.iter().map(|(w, _)| w.as_str()).collect();
    let backup_skipped = backup::place(
        setup,
        &mut book,
        &backup::JoinLinks { endings: &join_endings, prefixes: &join_prefixes },
        &ranked,
    );
    fill::short_forms(&pools, &|w| placed_words.contains(w), &mut book);

    // Phrases see every backup in `taken`, and run before extras so a word that lost its stroke
    // can still be given another.
    let phrases = {
        let pool_index: HashMap<&str, &[Candidate]> = pools.iter().collect();
        let stems: HashSet<&str> = links.values().map(|l| l.stem.as_str()).collect();
        let natural = |word: &str| {
            let sounds = setup.pron.get(word)?.first()?;
            let mut outline = setup.rules.outline(word, sounds)?;
            setup.rules.joined(&mut outline);
            Some(outline)
        };
        crate::phrases::place(setup, &mut book.entries, &mut book.taken, &pool_index, &stems, &natural, &is_literal_override)
    };
    // The grammar's question forms come last among the phrases: they leave every text that already
    // has an entry alone, and the number bar is free on all of them. See `crate::phrases::grammar`.
    let questions = crate::phrases::grammar::place_questions(setup, &mut book).map_err(anyhow::Error::msg)?;
    let extras_added = fill::extras(setup, &pools, &settled.offers, &mut book, None);
    let pool_index: HashMap<&str, &[Candidate]> = pools.iter().collect();
    let fixed_word = |w: &str| memorized_word(w) || placed_words.contains(w);
    let weak = weak::place(setup, &prose_words, &|w: &str| is_literal_override(w) || fixed_word(w), &|w, o| weak::rule_origin(&pool_index, w, o), &links, &mut book);
    let stranded: Vec<String> =
        fill::stranded(setup, &book, &settled.released, &noise).into_iter().filter(|w| !fixed_word(w)).collect();
    let splits = split::record(setup, &pools, &links, &book.entries, &book.splits);

    Ok(Generated {
        entries: book.entries,
        // only the core vocabulary counts: a gold-only word with no outline is just not written
        unresolved: book.unresolved.into_iter().filter(|w| !fixed_word(w)).filter(|w| setup.rank.get(w).is_some_and(|&r| r < common) && setup.pron.contains_key(w)).collect(),
        backup_skipped,
        stranded,
        contested: settled.contested,
        phrases_added: phrases.added,
        phrases_skipped: phrases.skipped,
        phrases_displaced: phrases.displaced,
        grammar,
        questions,
        extras_added,
        weak,
        pins: pin_report,
        links,
        prefix_links,
        splits,
    })
}

/// What a memorized or preferred word settled on, filed as another way in (see [`generate`]).
fn file_settled_spares(book: &mut Book, memorized: &dyn Fn(&str) -> bool, preferred: &dyn Fn(&str) -> bool) {
    // A memorized word's settled outline is typo protection beside its memorized one: an extra,
    // so every later pass sees one primary per word. One of more than one stroke protects nothing
    // (an extra is one stroke) and is let go.
    let spare = |e: &Entry| !matches!(e.origin, Origin::Memorized | Origin::Preferred) && is_primary_origin(e.origin) && memorized(&e.word);
    for entry in book.entries.iter().filter(|e| spare(e) && e.outline.len() > 1) {
        book.taken.remove(&render_outline(&entry.outline));
    }
    book.entries.retain(|e| !(spare(e) && e.outline.len() > 1));
    for entry in book.entries.iter_mut().filter(|e| spare(e)) {
        entry.origin = Origin::Extra;
    }
    // A word with a preferred outline keeps what it settled on, whatever its length, as another
    // way in: the outline it would have had is never lost.
    for entry in book.entries.iter_mut().filter(|e| e.origin != Origin::Preferred && is_primary_origin(e.origin) && preferred(&e.word)) {
        entry.origin = Origin::Alternate;
    }
}

/// `candidates` without their `-S` respellings ([`Origin::Voicing`]) when `word`'s final s is its
/// "-s" ending: that ending is always `-Z` (see `crate::family`), so *feels* is *feel* + `-Z`,
/// never `FĒLS`. A word whose own s is no ending keeps them (*always*,
/// *his*).
fn suffix_voicing_dropped(links: &HashMap<String, crate::family::Link>, word: &str, mut candidates: Vec<Candidate>) -> Vec<Candidate> {
    if links.get(word).is_some_and(|l| l.suffix == "s") {
        candidates.retain(|c| c.origin != Origin::Voicing);
    }
    candidates
}

/// The words the `pr` step writes (see `site/reference/pr-words.json`), flagged beside their
/// candidates. A memorized word's outline is its own, so the step writes nothing for it.
fn pr_words(candidates: Vec<Vec<Candidate>>, names: &[&str], memorized: &dyn Fn(&str) -> bool) -> (Vec<Vec<Candidate>>, Vec<bool>) {
    let pr_outline = |c: &Candidate| c.origin == Origin::Short(Step::Pr);
    let candidates: Vec<Vec<Candidate>> = candidates
        .into_iter()
        .zip(names)
        .map(|(mut list, word)| {
            if memorized(word) {
                list.retain(|c| !pr_outline(c));
            }
            list
        })
        .collect();
    let pr = candidates.iter().map(|list| list.iter().any(pr_outline)).collect();
    (candidates, pr)
}

/// Each word's single best entry among a list, respecting `Origin`: an `Origin::Alternate` or
/// `Origin::Extra` entry can never outrank any other entry for the same word on raw stroke/key
/// cost alone - its own doc
/// comment already claims it "never competes with the primary"; this is what actually makes that
/// true downstream, in both places that used to compare entries by `(len, keys)` alone.
pub fn best_entry_per_word<'a>(entries: impl Iterator<Item = &'a Entry>) -> HashMap<&'a str, &'a Entry> {
    let mut best: HashMap<&str, &Entry> = HashMap::new();
    for entry in entries {
        match best.get(entry.word.as_str()) {
            Some(&current) if priority(current) <= priority(entry) => {}
            _ => {
                best.insert(entry.word.as_str(), entry);
            }
        }
    }
    best
}

/// How good an entry is as its word's outline, lowest best: a memorized outline before anything,
/// then a preferred one (the person's own entry, see [`pins`]), then a vowel-key outline that replaced a `*` dodge ([`Origin::Weak`]), any other origin before another
/// pronunciation or an extra, then strokes, then keys and ergonomics as one number (a family
/// shape's `FAMILY_DISCOUNT` applied as the solver applied it, so a bonus short form that merely
/// ties it doesn't shadow it), then the outline itself, so the answer never depends on the order
/// entries were pushed in.
pub fn priority(e: &Entry) -> (u8, usize, u32, &[Stroke]) {
    // (a `pr` outline needs no discount here: its word has no bonus short form beside it)
    let discount = if e.origin == Origin::Family { FAMILY_DISCOUNT } else { 0 };
    (
        match e.origin {
            Origin::Memorized => 0,
            Origin::Preferred => 1,
            Origin::Weak => 2,
            Origin::Alternate | Origin::Extra | Origin::WeakAlternate => 4,
            _ => 3,
        },
        e.outline.len(),
        (KEY_WEIGHT * keys(&e.outline) + ergonomics::weighted_outline(&e.outline)).saturating_sub(discount),
        e.outline.as_slice(),
    )
}

/// Each memorized or preferred word's own outline: the best of its `Origin::Memorized` and
/// `Origin::Preferred` entries by [`priority`], the one `cheapest` reports for it. The passes that
/// index one primary per word lay this over theirs, so such a word is never represented by
/// anything else (its family follows this outline's shape).
pub fn fixed_primaries(entries: &[Entry]) -> HashMap<&str, &Entry> {
    best_entry_per_word(entries.iter().filter(|e| matches!(e.origin, Origin::Memorized | Origin::Preferred)))
}

/// Each word's cheapest outline (fewest strokes, then fewest keys) among a list of entries.
///
/// A standalone suffix's own entry (`rules/suffixes.toml`) never counts, even when its own
/// display text happens to also be a real word (`less`, `age`, `some`, `ism`, and 17 others): its
/// outline is a continuation-stroke fragment that is never a word by itself when struck alone
/// (the join key it carries refuses that, by design — see [the join key](site/reference/join-key.json)),
/// so it is never really "the outline" for that word even when it numerically looks cheapest. An
/// `Origin::Alternate` entry (another pronunciation's outline) is excluded from winning against
/// any other origin for the same word by [`best_entry_per_word`]'s own priority tier - see its
/// doc comment.
pub fn cheapest(entries: &[Entry]) -> HashMap<&str, &[Stroke]> {
    best_entry_per_word(entries.iter().filter(|e| e.origin != Origin::Suffix))
        .into_iter()
        .map(|(word, entry)| (word, entry.outline.as_slice()))
        .collect()
}

/// [`cheapest`] as keymux types it: a backup is only a word's outline when the word has no other
/// entry. Backups are never deployed (keymux reads such an outline with the solver), so a
/// one-stroke backup with fewer keys than a word's own entry must not stand for the word (`bit`
/// `TPW` types "to"). What the lookup and `quote` show; the generator's own `cheapest` is as it was.
pub fn cheapest_deployed(entries: &[Entry]) -> HashMap<&str, &[Stroke]> {
    let mut best = best_entry_per_word(entries.iter().filter(|e| !matches!(e.origin, Origin::Suffix | Origin::Backup)));
    for (word, entry) in best_entry_per_word(entries.iter().filter(|e| e.origin == Origin::Backup)) {
        best.entry(word).or_insert(entry);
    }
    best.into_iter().map(|(word, entry)| (word, entry.outline.as_slice())).collect()
}

/// Every outline in a generated dictionary, by its rendered text, to the word it writes.
pub fn index(generated: &Generated) -> HashMap<String, &str> {
    index_of(&generated.entries)
}

/// [`index`] over bare entries, such as a dictionary read back from disk (`crate::built`).
pub fn index_of(entries: &[Entry]) -> HashMap<String, &str> {
    entries
        .iter()
        .map(|e| (render_outline(&e.outline), e.word.as_str()))
        .collect()
}

/// Whether an entry made in this way is a word's own primary outline (not a short form, backup,
/// alternate, extra, phrase or suffix).
const fn is_primary_origin(origin: Origin) -> bool {
    matches!(
        origin,
        Origin::Memorized
            | Origin::Preferred
            | Origin::Brief
            | Origin::Rules
            | Origin::Spelling
            | Origin::Voicing
            | Origin::Ladder(_)
            | Origin::Family
            | Origin::Weak
    )
}

/// Every single-stroke word's primary outline, by its own bare stroke — what
/// `Rules::resolve` checks before reading an unmatched run's first stroke as
/// raw phonemes, so a continuation after a known word (`SKP/+-R`, "and" plus "-er") reads as that
/// word's own real text ("ander") instead of garbling the word itself ("sper", "and"'s own `SKP`
/// read as if it meant nothing). A standalone suffix's own entry is excluded the same way
/// [`cheapest`] excludes it everywhere else — its outline is a continuation-stroke fragment, never
/// a real word struck alone. An [`Origin::Phrase`] entry is excluded for the same reason as a
/// suffix, for the opposite reason: its `word` field is two words' own text ("of the"), not a real
/// single word a continuation stroke could sensibly follow at all (`"of the" + "-s"` would read
/// back as "of thes", nonsense) — see `site/reference/phrases.json`. Collision-free by construction: `taken`
/// already guarantees one word per outline text, so there is never more than one candidate for a
/// given stroke here. Only a word's primary counts, not its short forms, backups, extras or
/// alternates: the same word under four strokes would only repeat a reading it already gives.
/// Over bare entries, such as a dictionary read back from disk
/// (`crate::built`), where every word file entry stands in as a primary.
pub fn single_stroke_stems_of(entries: &[Entry]) -> HashMap<Stroke, String> {
    entries
        .iter()
        .filter(|e| is_primary_origin(e.origin))
        .filter_map(|e| match e.outline[..] {
            [stroke] => Some((stroke, e.word.clone())),
            _ => None,
        })
        .collect()
}

/// The shortest outline (fewest strokes, then fewest keys) from a list.
pub fn shortest(outlines: &[String]) -> Option<Vec<Stroke>> {
    outlines
        .iter()
        .filter_map(|o| parse_outline(o))
        .min_by_key(|o| (o.len(), keys(o)))
}

/// How many keys an outline takes to press.
pub fn keys(outline: &[Stroke]) -> u32 {
    outline.iter().map(|s| s.0.count_ones()).sum()
}

/// The tail of a contraction the frequency list's tokenizer split off on its own ("I've" counted
/// as "i" plus "'ve"). Never a word by itself - struck alone it would type " 've" with a space -
/// but with the full contraction's count it out-arbitrates real words for short strokes (it once
/// pushed "you" off `U`). Colloquial clipped words ("'cause", "'em", "'til") are real words and stay.
pub const CONTRACTION_TAILS: &[&str] = &["'s", "'d", "'ll", "'re", "'m", "'ve", "'t", "'n", "'a"];

/// The top-`top_n` bigrams by raw count (`setup.bigrams`), each paired with its candidate merged
/// outline where one exists - not yet checked against `taken` or against each other, mirroring
/// `compose_backup`'s own "found, not yet committed" boundary. `top_n` bounds the raw bigram list
/// scanned, ranked by count, *before* the eligibility filter - not the number of phrase entries
/// that end up committed, which is smaller once ineligible pairs, round-internal collisions, and
/// `taken` are all accounted for. See `site/reference/phrases.json`'s threshold section for how the real
/// eligible-set size was measured and why raw count (not a PMI/collocation ratio) is what ranks
/// bigrams here.
/// The pronoun's own entry is the capitalized "I" (see `generate`), while the bigram corpus and
/// the frequency list only ever spell it lowercase.
pub fn entry_word(word: &str) -> &str {
    if word == "i" { "I" } else { word }
}

/// How a word is actually written out: the pronoun "I", alone or leading a contraction ("i'm") or
/// as either half of a phrase entry ("i think"), is capitalized; everything else is as-is. Words
/// are keyed lowercase everywhere inside the generator, so this is applied only on the way out.
pub fn written(word: &str) -> String {
    word.split(' ')
        .map(|token| {
            if token == "i" || token.starts_with("i'") {
                format!("I{}", &token[1..])
            } else {
                token.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether every stroke of `outline` can be pressed (see [`Stroke::typable`]).
pub fn typable(outline: &[Stroke]) -> bool {
    outline.iter().all(|stroke| stroke.typable())
}

/// `outline` with every untypable stroke written as two (see [`Stroke::split_untypable`]).
pub fn split_untypable(outline: &[Stroke]) -> Option<Vec<Stroke>> {
    let mut out = Vec::with_capacity(outline.len() + 1);
    for stroke in outline {
        match stroke.split_untypable() {
            Some(pair) => out.extend(<[Stroke; 2]>::from(pair)),
            None => out.push(*stroke),
        }
    }
    typable(&out).then_some(out)
}

