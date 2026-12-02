//! `translate`: English text to the strokes a theory writes it in, as few strokes as its
//! dictionary allows.
//!
//! The text is read a paragraph at a time (blank lines part paragraphs; the lines of one are
//! joined) and cut into words and punctuation. Each run of words between two punctuation marks is
//! segmented by a small dynamic program that takes the fewest strokes in all (then the fewest
//! keys, then the fewest pieces), choosing at each word between a multi-word entry of the
//! dictionary itself (`as well as`, `in the`: exact entries only, six words down to two), the
//! phrasing grammar for lyk (`I was`, `she has been`), and the word's own best outline. A word with
//! no entry tries its capitalized entry (`sarah`: `Sarah`), then a stem and a suffix or prefix
//! entry, else is shown as `?` (fingerspelling only with `--spell`). Punctuation is whatever the
//! dictionary writes the mark with (`{.}`, `{^.}{-|}`, ...); a theory that has no stroke for a
//! mark or for capitalizing borrows Plover's, and the piece is marked. Capitals: the word after a
//! mark that capitalizes is free; any other capitalized word takes its exact-case entry, else the
//! capitalize stroke and the lowercase word; a word in capitals is its lowercase entry behind the
//! uppercase stroke (`{<}`), or flagged when the dictionary has none. `Dr.` is one word when the
//! dictionary has `Dr.` and no `Dr`.

use crate::answer::{Ask, How, Lookup, Mark};
use crate::generate;
use crate::stroke::Stroke;
use anyhow::{Context, Result, bail};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

/// Longest dictionary phrase tried, in words.
const MAX_PHRASE: usize = 6;

/// Most words handed to the phrasing grammar at once.
const MAX_GRAMMAR: usize = 8;

/// The cost a missing piece counts for in the segmentation: anything that types the words beats it.
const MISSING_COST: usize = 1000;

/// How a piece's outline came to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A dictionary entry for the one word (or a lyk outline keymux types it with)
    Word,
    /// A dictionary entry whose text is several words
    Phrase,
    /// lyk's phrasing grammar: several words in one stroke
    Grammar,
    /// Built from entries: a stem and a suffix or prefix, the parts of a hyphenated word
    Composed,
    /// One letter (or digit) a stroke
    Spelled,
    /// A punctuation mark
    Punct,
    /// The stroke that capitalizes the next word
    Capital,
    /// The stroke that writes the next word in capitals (`{<}`)
    Upper,
}

/// An outline for a piece, as the theory writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// As shown: the dictionary's own key for other theories, lyk's short notation for lyk
    pub shown: String,
    pub strokes: usize,
    pub keys: u32,
    pub kind: Kind,
    /// Some stroke of it is Plover's, the theory having none of its own
    pub borrowed: bool,
    /// The dictionary text it types (what says whether a mark capitalizes the next word)
    pub text: String,
}

impl Outline {
    /// Strokes joined into one outline, of `kind`.
    fn join(parts: &[Self], kind: Kind, text: &str) -> Self {
        Self {
            shown: parts.iter().map(|p| p.shown.as_str()).collect::<Vec<_>>().join("/"),
            strokes: parts.iter().map(|p| p.strokes).sum(),
            keys: parts.iter().map(|p| p.keys).sum(),
            kind,
            borrowed: parts.iter().any(|p| p.borrowed),
            text: text.to_owned(),
        }
    }

    /// The same outline, marked as Plover's.
    fn lent(self) -> Self {
        Self { borrowed: true, ..self }
    }

    const fn rank(&self) -> (usize, u32) {
        (self.strokes, self.keys)
    }
}

/// One piece of the translation: the words (or mark) it types and its outline, `None` when
/// nothing types it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub words: String,
    pub outline: Option<Outline>,
    /// How many words of the text it covers (0 for a mark or the capitalize stroke)
    pub covers: usize,
    /// Words in capitals the dictionary has no uppercase stroke for: typed lowercase
    pub caps_unwritten: bool,
}

/// What a theory can say about text.
pub trait Theory {
    /// The best outline of the entry with exactly this text.
    fn entry(&self, text: &str) -> Option<Outline>;
    /// A lowercase word's best outline: its entry, else composed (else spelled, when spelling is
    /// on).
    fn word(&self, lower: &str) -> Option<Outline>;
    /// The phrasing grammar: how many of `words` (from the first) one stroke writes, and that
    /// stroke.
    fn grammar(&self, _words: &[&str]) -> Option<(usize, Outline)> {
        None
    }
    /// A punctuation mark; `opening` for a quote or bracket that opens.
    fn punct(&self, mark: &str, opening: bool) -> Option<Outline>;
    /// The stroke that capitalizes the next word.
    fn capital(&self) -> Option<Outline>;
    /// The theory's own stroke that writes the next word in capitals (`{<}`); never borrowed.
    fn upper(&self) -> Option<Outline> {
        self.entry("{<}").map(|o| Outline { kind: Kind::Upper, ..o })
    }
    /// A number written as digits: its entry (else spelled, when spelling is on).
    fn number(&self, digits: &str) -> Option<Outline>;
}

/// Whether a mark's text capitalizes the word after it.
#[must_use]
pub fn capitalizes(text: &str) -> bool {
    text.contains("-|") || matches!(text, "{.}" | "{?}" | "{!}")
}

/// The keys of an outline in a dictionary's own notation: every key letter, `*` and `#`.
fn notation_keys(outline: &str) -> u32 {
    u32::try_from(outline.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '*' | '#')).count()).unwrap_or(u32::MAX)
}

/// What punctuation text says once its attaching and casing marks are gone: `{^.}{-|}` is `.`,
/// `{~|"^}` is `"`. `None` for anything with a letter or digit in it (a command, a word).
fn punct_core(text: &str) -> Option<String> {
    let mut core = text.to_owned();
    for strip in ["{-|}", "{>}", "{<}", "{*-|}", "~|"] {
        core = core.replace(strip, "");
    }
    let core: String = core.chars().filter(|c| !matches!(c, '{' | '}' | '^' | '&')).collect();
    let core = core.trim().to_owned();
    (!core.is_empty() && !core.chars().any(char::is_alphanumeric)).then_some(core)
}

/// How well a dictionary text fits a mark where it stands (lower is better).
fn punct_fit(text: &str, mark: &str, opening: bool) -> u8 {
    let attaches_before = text.starts_with("{^") || text.starts_with("{&");
    let attaches_after = text.ends_with("^}");
    let mut rank = if text == format!("{{{mark}}}") {
        0
    } else if opening {
        if attaches_after && !attaches_before { 1 } else { 3 }
    } else if mark == "--" {
        u8::from(attaches_before && attaches_after)
    } else if attaches_before && !attaches_after {
        1
    } else if attaches_after {
        4
    } else {
        2
    };
    if text.starts_with("{&") {
        rank = rank.max(2);
    }
    // A sentence's end should capitalize what follows; a colon or comma should not
    let ends = matches!(mark, "." | "?" | "!");
    if ends != capitalizes(text) {
        rank += 1;
    }
    rank
}

/// The suffixes a word with no entry is composed from, and the texts a dictionary writes each with.
const SUFFIXES: &[(&str, &[&str])] = &[
    ("'s", &["{^'s}", "{^}'s"]),
    ("s'", &["{^s'}"]),
    ("ings", &["{^ings}"]),
    ("ing", &["{^ing}"]),
    ("ed", &["{^ed}"]),
    ("es", &["{^es}"]),
    ("s", &["{^s}"]),
    ("ers", &["{^ers}"]),
    ("er", &["{^er}"]),
    ("est", &["{^est}"]),
    ("ly", &["{^ly}"]),
    ("ness", &["{^ness}"]),
    ("ment", &["{^ment}"]),
    ("ments", &["{^ments}"]),
    ("ful", &["{^ful}"]),
    ("less", &["{^less}"]),
    ("able", &["{^able}"]),
    ("ity", &["{^ity}"]),
    ("ize", &["{^ize}"]),
    ("ation", &["{^ation}"]),
    ("al", &["{^al}"]),
    ("ally", &["{^ally}"]),
];

/// The prefixes a word with no entry is composed from.
const PREFIXES: &[(&str, &[&str])] = &[
    ("un", &["{un^}"]),
    ("re", &["{re^}"]),
    ("dis", &["{dis^}"]),
    ("pre", &["{pre^}"]),
    ("non", &["{non^}", "{non-^}"]),
    ("over", &["{over^}"]),
    ("under", &["{under^}"]),
];

/// The stems a suffix may have been glued to: as cut, with the `e` the suffix took off
/// (`mak|ing`), with a doubled last consonant single (`runn|ing`), with `i` back to `y`
/// (`studi|es`).
fn stems(stem: &str) -> Vec<String> {
    let mut out = vec![stem.to_owned(), format!("{stem}e")];
    let chars: Vec<char> = stem.chars().collect();
    if let [.., a, b] = chars.as_slice()
        && a == b
        && !"aeiou".contains(*a)
    {
        out.push(chars[..chars.len() - 1].iter().collect());
    }
    if let Some(head) = stem.strip_suffix('i') {
        out.push(format!("{head}y"));
    }
    out
}

/// Composition and spelling over any theory's entries: what a theory with no rules of its own
/// does for a word it lacks.
fn compose(theory: &impl Theory, word: &str, depth: u8) -> Option<Outline> {
    let mut best: Option<Outline> = None;
    let mut consider = |candidate: Outline| {
        if best.as_ref().is_none_or(|b| candidate.rank() < b.rank()) {
            best = Some(candidate);
        }
    };
    let part = |text: &str| -> Option<Outline> {
        theory.entry(text).or_else(|| if depth > 1 { compose(theory, text, depth - 1) } else { None })
    };
    let affix = |texts: &[&str]| texts.iter().find_map(|t| theory.entry(t));
    for (suffix, texts) in SUFFIXES {
        let Some(stem) = word.strip_suffix(suffix).filter(|s| s.chars().count() >= 2) else { continue };
        let Some(end) = affix(texts) else { continue };
        for stem in stems(stem) {
            if let Some(start) = part(&stem) {
                consider(Outline::join(&[start, end.clone()], Kind::Composed, word));
            }
        }
    }
    for (prefix, texts) in PREFIXES {
        let Some(rest) = word.strip_prefix(prefix).filter(|s| s.chars().count() >= 3) else { continue };
        if let (Some(start), Some(rest)) = (affix(texts), part(rest)) {
            consider(Outline::join(&[start, rest], Kind::Composed, word));
        }
    }
    if word.contains('-') && depth > 1 {
        let hyphen = theory.punct("-", false).or_else(|| theory.entry("{^-^}"));
        let parts: Option<Vec<Outline>> = word.split('-').map(|p| theory.entry(p).or_else(|| compose(theory, p, 1))).collect();
        if let (Some(hyphen), Some(parts)) = (hyphen, parts) {
            let mut all = Vec::new();
            for (n, p) in parts.into_iter().enumerate() {
                if n > 0 {
                    all.push(hyphen.clone());
                }
                all.push(p);
            }
            consider(Outline::join(&all, Kind::Composed, word));
        }
    }
    best
}

/// A dictionary read from a file (or a table of entries), indexed by text.
#[derive(Default)]
pub struct Plain {
    by_text: HashMap<String, Outline>,
    /// Every punctuation entry: what it says, its text, its outline
    punct: Vec<(String, Outline)>,
    /// Fingerspelled letters and digits, as the dictionary writes them
    letters: HashMap<char, Outline>,
    /// Plover's, for a mark, the capitalize stroke or (spelling) a letter this theory has none of
    fallback: Option<Box<Self>>,
    /// Fingerspell a word or number nothing else writes (`--spell`; off by default)
    spell: bool,
}

impl Plain {
    /// From a dictionary file's entries, outline to text.
    #[must_use]
    pub fn from_dictionary(dict: &BTreeMap<String, String>) -> Self {
        Self::from_items(dict.iter().map(|(outline, text)| {
            let strokes = outline.split('/').count();
            (text.clone(), Outline { shown: outline.clone(), strokes, keys: notation_keys(outline), kind: Kind::Word, borrowed: false, text: text.clone() })
        }))
    }

    /// From (text, outline) pairs; of several outlines for a text, the fewest strokes, then keys,
    /// then the shortest outline is kept.
    pub fn from_items(items: impl IntoIterator<Item = (String, Outline)>) -> Self {
        let mut by_text: HashMap<String, Outline> = HashMap::new();
        for (text, outline) in items {
            let better = |current: &Outline| (outline.strokes, outline.keys, outline.shown.len(), &outline.shown) < (current.strokes, current.keys, current.shown.len(), &current.shown);
            match by_text.get(&text) {
                Some(current) if !better(current) => {}
                _ => {
                    by_text.insert(text, outline);
                }
            }
        }
        let mut punct: Vec<(String, Outline)> = by_text.iter().filter_map(|(text, o)| Some((punct_core(text)?, o.clone()))).collect();
        punct.sort_by(|a, b| (a.1.strokes, a.1.keys, &a.1.shown).cmp(&(b.1.strokes, b.1.keys, &b.1.shown)));
        let mut letters: HashMap<char, Outline> = HashMap::new();
        for (text, outline) in &by_text {
            let bare = text.strip_prefix("{>}").unwrap_or(text);
            let Some(inner) = bare.strip_prefix("{&").and_then(|t| t.strip_suffix('}')) else { continue };
            let mut chars = inner.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else { continue };
            if !c.is_alphanumeric() {
                continue;
            }
            let ours = Outline { kind: Kind::Spelled, ..outline.clone() };
            match letters.get(&c) {
                Some(current) if current.rank() <= ours.rank() => {}
                _ => {
                    letters.insert(c, ours);
                }
            }
        }
        Self { by_text, punct, letters, fallback: None, spell: false }
    }

    /// The same, borrowing Plover's (`fallback`) marks, capitalize stroke and letters it lacks.
    #[must_use]
    pub fn with_fallback(mut self, fallback: Self) -> Self {
        self.fallback = Some(Box::new(fallback));
        self
    }

    /// The same, fingerspelling (`on`) a word or number nothing else writes.
    #[must_use]
    pub const fn spelling(mut self, on: bool) -> Self {
        self.spell = on;
        self
    }

    fn own_punct(&self, mark: &str, opening: bool) -> Option<Outline> {
        self.punct
            .iter()
            .filter(|(core, _)| core == mark)
            .min_by_key(|(_, o)| (punct_fit(&o.text, mark, opening), o.strokes, o.keys))
            .map(|(_, o)| Outline { kind: Kind::Punct, ..o.clone() })
    }

    fn own_capital(&self) -> Option<Outline> {
        ["{-|}", "{}{-|}", "{ }{-|}"].iter().find_map(|t| self.by_text.get(*t)).map(|o| Outline { kind: Kind::Capital, ..o.clone() })
    }

    /// A letter or digit, fingerspelled: an uppercase letter falls back to the lowercase one.
    fn letter(&self, c: char) -> Option<Outline> {
        let own = self.letters.get(&c).or_else(|| self.letters.get(&c.to_ascii_lowercase())).cloned();
        own.or_else(|| self.fallback.as_ref()?.letter(c).map(Outline::lent))
    }

    /// Every character of `word` fingerspelled, or `None` if one has no stroke.
    fn spell(&self, word: &str) -> Option<Outline> {
        let letters: Option<Vec<Outline>> = word.chars().map(|c| self.letter(c)).collect();
        Some(Outline::join(&letters?, Kind::Spelled, word))
    }
}

impl Theory for Plain {
    fn entry(&self, text: &str) -> Option<Outline> {
        self.by_text.get(text).cloned()
    }

    fn word(&self, lower: &str) -> Option<Outline> {
        self.entry(lower).or_else(|| compose(self, lower, 2)).or_else(|| if self.spell { self.spell(lower) } else { None })
    }

    fn punct(&self, mark: &str, opening: bool) -> Option<Outline> {
        self.own_punct(mark, opening).or_else(|| self.fallback.as_ref()?.own_punct(mark, opening).map(Outline::lent))
    }

    fn capital(&self) -> Option<Outline> {
        self.own_capital().or_else(|| self.fallback.as_ref()?.own_capital().map(Outline::lent))
    }

    fn number(&self, digits: &str) -> Option<Outline> {
        self.entry(digits).or_else(|| if self.spell { self.spell(digits) } else { None })
    }
}

/// lyk: the built dictionary through `Lookup` (each word as `lookup --fast` answers it, the
/// phrasing grammar, phrase entries) and the reserved tables for marks and letters.
pub struct Lyk<'a, 'b> {
    lookup: &'b Lookup<'a>,
    reserved: Plain,
    words: RefCell<HashMap<String, Option<Outline>>>,
    /// Keep the lookup's spelled answer (`--spell`); otherwise such a word is missing
    spell: bool,
}

impl<'a, 'b> Lyk<'a, 'b> {
    #[must_use]
    pub fn new(lookup: &'b Lookup<'a>, spell: bool) -> Self {
        let reserved = Plain::from_items(
            generate::reserved_entries().unwrap_or_default().into_iter().map(|r| (r.shown.clone(), Self::outline(&r.outline, Kind::Word, &r.shown))),
        );
        Self { lookup, reserved: reserved.spelling(spell), words: RefCell::new(HashMap::new()), spell }
    }

    fn outline(strokes: &[Stroke], kind: Kind, text: &str) -> Outline {
        Outline {
            shown: crate::notation::shown().outline(strokes),
            strokes: strokes.len(),
            keys: generate::keys(strokes),
            kind,
            borrowed: false,
            text: text.to_owned(),
        }
    }

    fn answer(&self, lower: &str) -> Option<Outline> {
        let answer = self.lookup.answer(lower, Ask { fast: true, stroke_mode: false, extra: 0 });
        let row = answer.rows.iter().find(|r| matches!(r.mark, Mark::Entry | Mark::Missing) && !r.word.is_empty() && !r.word.contains(' '))?;
        let cell = row.cells[0].as_ref()?;
        let kind = match cell.how {
            How::Composed(_) => Kind::Composed,
            How::Spelled if self.spell => Kind::Spelled,
            How::Spelled => return None,
            How::Entry | How::Reading | How::Solver => Kind::Word,
        };
        Some(Self::outline(&cell.strokes, kind, lower))
    }
}

impl Theory for Lyk<'_, '_> {
    fn entry(&self, text: &str) -> Option<Outline> {
        let kind = if text.contains(' ') { Kind::Phrase } else { Kind::Word };
        self.lookup.dictionary().get(text).map(|o| Self::outline(o, kind, text)).or_else(|| self.reserved.entry(text))
    }

    fn word(&self, lower: &str) -> Option<Outline> {
        if let Some(found) = self.words.borrow().get(lower) {
            return found.clone();
        }
        // A word that reads as stroke notation (digits alone) is not asked
        let found = if lower.chars().any(char::is_lowercase) { self.answer(lower) } else { self.entry(lower) };
        self.words.borrow_mut().insert(lower.to_owned(), found.clone());
        found
    }

    fn grammar(&self, words: &[&str]) -> Option<(usize, Outline)> {
        let (covered, stroke, text) = self.lookup.grammar_phrase(words)?;
        Some((covered, Self::outline(&[stroke], Kind::Grammar, &text)))
    }

    fn punct(&self, mark: &str, opening: bool) -> Option<Outline> {
        self.reserved.punct(mark, opening)
    }

    fn capital(&self) -> Option<Outline> {
        self.reserved.capital()
    }

    fn number(&self, digits: &str) -> Option<Outline> {
        self.lookup.dictionary().get(digits).map(|o| Self::outline(o, Kind::Word, digits)).or_else(|| self.reserved.number(digits))
    }
}

/// The theories known by name: lyk, Plover, Lapwing, and every `theory-NAME.json` in `data`'s
/// dictionaries, with the files each is read from in merge order (a later file overrides an
/// earlier one on the same outline); none for lyk, which is the built dictionary. Plover and
/// Lapwing are their main dictionary over the ones they ship beside it (commands, numbers,
/// proper nouns).
#[must_use]
pub fn named_theories(data: &Path) -> Vec<(String, Vec<PathBuf>)> {
    let dicts = data.join("dictionaries");
    let files = |names: &[&str]| names.iter().map(|n| dicts.join(n)).filter(|p| p.exists()).collect::<Vec<_>>();
    let mut found: Vec<(String, Vec<PathBuf>)> = vec![
        ("lyk".to_owned(), Vec::new()),
        ("plover".to_owned(), files(&["plover-commands.json", "plover-main.json"])),
        ("lapwing".to_owned(), files(&["lapwing-commands.json", "lapwing-numbers.json", "lapwing-proper-nouns.json", "lapwing-base.json"])),
    ];
    let mut others: Vec<(String, Vec<PathBuf>)> = std::fs::read_dir(&dicts)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let theory = name.strip_prefix("theory-")?.strip_suffix(".json")?.to_owned();
            Some((theory, vec![e.path()]))
        })
        .collect();
    others.sort();
    found.extend(others);
    found
}

/// What `--theory` names: lyk's built dictionary (through `Lookup`), or dictionary files merged.
#[derive(Debug)]
pub enum Source {
    Lyk,
    Files {
        /// What the summary calls it: the values given, joined by `+`
        label: String,
        dictionary: BTreeMap<String, String>,
        /// Plover alone: nothing to borrow
        is_plover: bool,
    },
}

/// `~/x` as `$HOME/x`.
fn expand_home(value: &str) -> PathBuf {
    match (value.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(value),
    }
}

/// Whether a file is one `data::load_dictionary` reads: `.json` or `.rtf` (RTF/CRE), any case.
fn is_dictionary_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json") || e.eq_ignore_ascii_case("rtf"))
}

/// The dictionary files of a folder, in file-name order: every `*.json` and `*.rtf`, any case,
/// hidden files (`.keymux-notation.json`) left out.
fn folder_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| dir.display().to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_dictionary_file(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .collect();
    files.sort();
    Ok(files)
}

/// What the `--theory` values name, merged left to right (each value, and each file of a folder
/// in file-name order, overrides what came before on the same outline). A value is an existing
/// file or folder (`~` expanded) first, else a theory name. A folder's file that is not a
/// dictionary (JSON that is not an object of strings) is skipped with a note in `notes`; a file
/// named on its own must be one. `lyk` (the built dictionary) stands alone.
pub fn resolve(values: &[String], data: &Path, notes: &mut Vec<String>) -> Result<Source> {
    let names = named_theories(data);
    let list = || names.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    if values.iter().any(|v| v.eq_ignore_ascii_case("lyk")) {
        if values.len() > 1 {
            bail!("`lyk` (the built dictionary) cannot be merged with other dictionaries; give its folder (out/lyk) as a path instead");
        }
        return Ok(Source::Lyk);
    }
    let mut dictionary = BTreeMap::new();
    let mut add = |file: &Path, in_folder: bool, notes: &mut Vec<String>| -> Result<()> {
        match crate::data::load_dictionary(file) {
            Ok(entries) => dictionary.extend(entries),
            Err(e) if in_folder => notes.push(format!("skipped {}: not a dictionary ({})", file.display(), e.root_cause())),
            Err(e) => return Err(e),
        }
        Ok(())
    };
    for value in values {
        let path = expand_home(value);
        if path.is_dir() {
            let files = folder_files(&path)?;
            if files.is_empty() {
                bail!("{} has no dictionary (*.json, *.rtf)", path.display());
            }
            for file in files {
                add(&file, true, notes)?;
            }
        } else if path.is_file() {
            if !is_dictionary_file(&path) {
                bail!("{}: not a dictionary file this reads (.json or .rtf)", path.display());
            }
            add(&path, false, notes)?;
        } else if let Some((_, files)) = names.iter().find(|(n, _)| n.eq_ignore_ascii_case(value)) {
            if files.is_empty() {
                bail!("no dictionary for \"{value}\" in {}: run `lyk fetch`", data.join("dictionaries").display());
            }
            for file in files {
                add(file, false, notes)?;
            }
        } else {
            bail!("no theory \"{value}\" and no such file or folder; a value is a dictionary file (JSON or RTF), a folder of them, or one of: {}", list());
        }
    }
    let is_plover = values.len() == 1 && values[0].eq_ignore_ascii_case("plover");
    Ok(Source::Files { label: values.join("+"), dictionary, is_plover })
}

/// A piece of text as read: a word (letters, digits, inner `'`, `-` and `.` between digits) or a
/// punctuation mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    /// The mark (`.`, `--`, `...`, `"`) and whether it opens (a quote or bracket before a word)
    Punct(String, bool),
}

/// The paragraphs of `text`: blank lines part them, the lines of one are joined by spaces.
#[must_use]
pub fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                out.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line.trim());
        }
    }
    if !current.is_empty() {
        out.push(current.join(" "));
    }
    out
}

/// Curly quotes and apostrophes straight, dashes as `--`, the ellipsis character as `...`.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' => out.push('\''),
            '\u{201c}' | '\u{201d}' | '\u{00ab}' | '\u{00bb}' => out.push('"'),
            '\u{2014}' | '\u{2013}' => out.push_str(" -- "),
            '\u{2026}' => out.push_str("..."),
            '\u{00a0}' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// The tokens of one paragraph.
#[must_use]
pub fn tokens(paragraph: &str) -> Vec<Token> {
    let text = normalize(paragraph);
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_alphanumeric() {
            let start = i;
            while i < chars.len() {
                let d = chars[i];
                let next_alnum = chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
                let joins = match d {
                    '\'' | '-' => next_alnum,
                    '.' | ',' => next_alnum && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit(),
                    _ => false,
                };
                if d.is_alphanumeric() || (joins && i > start) {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(Token::Word(chars[start..i].iter().collect()));
            continue;
        }
        // A run of the same mark is one mark (`...`, `--`, `?!` stays two)
        let start = i;
        while i < chars.len() && chars[i] == c && matches!(c, '.' | '-') {
            i += 1;
        }
        if i == start {
            i += 1;
        }
        let mut mark: String = chars[start..i].iter().collect();
        if mark == "-" {
            "--".clone_into(&mut mark); // a hyphen standing alone is a dash
        }
        if mark.starts_with("..") {
            "...".clone_into(&mut mark);
        }
        let before_space = start == 0 || chars[start - 1].is_whitespace() || matches!(chars[start - 1], '(' | '[' | '"');
        let opening = matches!(mark.as_str(), "(" | "[" | "{") || (matches!(mark.as_str(), "\"" | "'") && before_space);
        out.push(Token::Punct(mark, opening));
    }
    out
}

/// Strokes, keys, pieces: what the segmentation keeps lowest, in that order.
type Cost = (usize, u32, usize);

/// The cost of a list of pieces: strokes (a missing piece counts [`MISSING_COST`]), keys, pieces.
fn cost(pieces: &[Piece]) -> Cost {
    let mut total = (0, 0, pieces.len());
    for piece in pieces {
        match &piece.outline {
            Some(o) => {
                total.0 += o.strokes;
                total.1 += o.keys;
            }
            None => total.0 += MISSING_COST,
        }
    }
    total
}

fn is_capitalized(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

/// `word` with its first letter lowercase.
fn lower_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// A word in capitals (`HE`, `NASA`): two letters or more, none lowercase.
fn is_all_caps(word: &str) -> bool {
    word.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !word.chars().any(char::is_lowercase)
}

/// `word` with its first letter uppercase.
fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn piece(words: &str, outline: Option<Outline>, covers: usize) -> Piece {
    Piece { words: words.to_owned(), outline, covers, caps_unwritten: false }
}

/// A lowercase word's outline: what the theory writes for it, else (spelled or nothing) its
/// capitalized entry (`sarah`: `Sarah`).
fn lower_word(theory: &impl Theory, lower: &str) -> Option<Outline> {
    let found = theory.word(lower);
    if found.as_ref().is_some_and(|o| o.kind != Kind::Spelled) {
        return found;
    }
    theory.entry(&upper_first(lower)).or(found)
}

/// Words in capitals, written lowercase: behind the theory's uppercase stroke, else flagged as
/// typed lowercase. Nothing is added in front of a word nothing types.
fn with_upper(theory: &impl Theory, mut pieces: Vec<Piece>) -> Vec<Piece> {
    if pieces.iter().any(|p| p.outline.is_none()) {
        return pieces;
    }
    if let Some(upper) = theory.upper() {
        return std::iter::once(piece("^^", Some(upper), 0)).chain(pieces).collect();
    }
    for p in &mut pieces {
        p.caps_unwritten = true;
    }
    pieces
}

/// `pieces` behind the capitalize stroke, when one is needed and the theory has one.
fn with_capital(theory: &impl Theory, needed: bool, pieces: Vec<Piece>) -> Vec<Piece> {
    match theory.capital().filter(|_| needed) {
        Some(capital) => std::iter::once(piece("^", Some(capital), 0)).chain(pieces).collect(),
        None => pieces,
    }
}

/// One word on its own: its entry, its capital handled (`free` when the word starts a sentence
/// and the mark before already capitalizes it).
fn single(theory: &impl Theory, word: &str, free: bool) -> Vec<Piece> {
    if word.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) {
        return vec![piece(word, theory.number(word), 1)];
    }
    let lower = word.to_lowercase();
    let exact = theory.entry(word);
    if is_all_caps(word) {
        // `NASA` as an entry, else the lowercase word in capitals
        return exact.map_or_else(
            || with_upper(theory, vec![piece(word, lower_word(theory, &lower), 1)]),
            |exact| vec![piece(word, Some(exact), 1)],
        );
    }
    if !is_capitalized(word) {
        let found = if word == lower { lower_word(theory, &lower) } else { exact.or_else(|| lower_word(theory, &lower)) };
        return vec![piece(word, found, 1)];
    }
    if free {
        let own = theory.entry(&lower_first(word)).or_else(|| theory.entry(&lower));
        let found = own.or(exact).or_else(|| lower_word(theory, &lower));
        return vec![piece(word, found, 1)];
    }
    // The exact-case entry, else the capitalize stroke and the word: whichever is cheaper when
    // both type it
    let capitalized = theory.capital().and_then(|_| theory.word(&lower)).map(|found| with_capital(theory, true, vec![piece(word, Some(found), 1)]));
    match (exact, capitalized) {
        (Some(exact), Some(other)) if cost(&other) < cost(&[piece(word, Some(exact.clone()), 1)]) => other,
        (Some(exact), _) => vec![piece(word, Some(exact), 1)],
        (None, Some(other)) => other,
        (None, None) => vec![piece(word, lower_word(theory, &lower), 1)],
    }
}

/// Every way to write the words from `at` on, as (words covered, pieces).
fn candidates(theory: &impl Theory, words: &[&str], at: usize, free: bool) -> Vec<(usize, Vec<Piece>)> {
    let mut out = vec![(1, single(theory, words[at], free))];
    let first = words[at];
    let needs_capital = |text: &str| is_capitalized(first) && !free && !is_capitalized(text);
    for n in 2..=MAX_PHRASE.min(words.len() - at) {
        let span = &words[at..at + n];
        if span.iter().any(|w| w.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let text = span.join(" ");
        // A phrase in capitals (`AS WELL AS`): the lowercase entry in capitals
        if span.iter().all(|w| !w.chars().any(char::is_lowercase)) && span.iter().any(|w| is_all_caps(w)) && theory.entry(&text).is_none() {
            if let Some(outline) = theory.entry(&text.to_lowercase()) {
                let outline = Outline { kind: Kind::Phrase, ..outline };
                out.push((n, with_upper(theory, vec![piece(&text, Some(outline), n)])));
            }
            continue;
        }
        let found = theory.entry(&text).map(|o| (o, false)).or_else(|| {
            let lowered = lower_first(&text);
            (lowered != text).then(|| theory.entry(&lowered)).flatten().map(|o| (o, true))
        });
        if let Some((outline, lowered)) = found {
            let outline = Outline { kind: Kind::Phrase, ..outline };
            out.push((n, with_capital(theory, lowered && needs_capital(&outline.text), vec![piece(&text, Some(outline), n)])));
        }
    }
    let upto = (at + MAX_GRAMMAR).min(words.len());
    if let Some((n, outline)) = theory.grammar(&words[at..upto]).filter(|(n, _)| *n >= 1 && at + n <= words.len()) {
        let text = words[at..at + n].join(" ");
        let pieces = vec![piece(&text, Some(outline.clone()), n)];
        if words[at..at + n].iter().any(|w| is_all_caps(w)) {
            out.push((n, with_upper(theory, pieces)));
        } else {
            out.push((n, with_capital(theory, needs_capital(&outline.text), pieces)));
        }
    }
    out
}

/// The fewest-stroke way to write a run of words (no punctuation inside), `free` when its first
/// word's capital costs nothing.
pub fn segment(theory: &impl Theory, words: &[&str], free: bool) -> Vec<Piece> {
    let n = words.len();
    // best[i]: the cheapest pieces for words[..i]
    let mut best: Vec<Option<(Cost, Vec<Piece>)>> = vec![None; n + 1];
    best[0] = Some(((0, 0, 0), Vec::new()));
    for at in 0..n {
        let Some((_, before)) = best[at].clone() else { continue };
        for (covered, pieces) in candidates(theory, words, at, free && at == 0) {
            let mut all = before.clone();
            all.extend(pieces);
            let total = cost(&all);
            if best[at + covered].as_ref().is_none_or(|(c, _)| total < *c) {
                best[at + covered] = Some((total, all));
            }
        }
    }
    best[n].take().map_or_else(Vec::new, |(_, pieces)| pieces)
}

/// `tokens` with a word and the period after it made one word (`Dr.`, `etc.`) where the
/// dictionary has that text as an entry and none for the word alone: that period ends no
/// sentence.
fn abbreviations(theory: &impl Theory, tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        if let Token::Word(word) = &token
            && matches!(tokens.peek(), Some(Token::Punct(mark, _)) if mark == ".")
        {
            let dotted = format!("{word}.");
            let alone = theory.entry(word).is_some() || theory.entry(&word.to_lowercase()).is_some();
            if !alone && (theory.entry(&dotted).is_some() || theory.entry(&lower_first(&dotted)).is_some()) {
                tokens.next();
                out.push(Token::Word(dotted));
                continue;
            }
        }
        out.push(token);
    }
    out
}

/// A paragraph's pieces. `free` says whether the paragraph's first word is capitalized for nothing
/// (the mark that ended the last paragraph capitalizes); the returned flag says the same for the
/// next.
pub fn translate_paragraph(theory: &impl Theory, paragraph: &str, mut free: bool) -> (Vec<Piece>, bool) {
    let mut pieces = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let flush = |run: &mut Vec<String>, pieces: &mut Vec<Piece>, free: &mut bool| {
        if !run.is_empty() {
            let words: Vec<&str> = run.iter().map(String::as_str).collect();
            pieces.extend(segment(theory, &words, *free));
            run.clear();
            *free = false;
        }
    };
    for token in abbreviations(theory, tokens(paragraph)) {
        match token {
            Token::Word(word) => run.push(word),
            Token::Punct(mark, opening) => {
                flush(&mut run, &mut pieces, &mut free);
                let outline = theory.punct(&mark, opening).or_else(|| theory.entry(&mark));
                // A quote or bracket leaves the capital as it was (`?"` still capitalizes)
                let wraps = matches!(mark.as_str(), "\"" | "'" | "(" | ")" | "[" | "]");
                if !wraps {
                    free = outline.as_ref().map_or(matches!(mark.as_str(), "." | "?" | "!"), |o| capitalizes(&o.text));
                }
                pieces.push(piece(&mark, outline.map(|o| Outline { kind: Kind::Punct, ..o }), 0));
            }
        }
    }
    flush(&mut run, &mut pieces, &mut free);
    (pieces, free)
}

/// Every paragraph of `text`, translated.
pub fn translate(theory: &impl Theory, text: &str) -> Vec<Vec<Piece>> {
    let mut free = false;
    paragraphs(text)
        .iter()
        .map(|p| {
            let (pieces, next) = translate_paragraph(theory, p, free);
            free = next;
            pieces
        })
        .collect()
}

/// How the translation is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Strokes over the words they type, aligned and wrapped, with a legend and a summary
    Pretty,
    /// The outlines alone, a line per paragraph
    Strokes,
    /// `words<TAB>outline` per piece
    Tsv,
}

impl Mode {
    /// The mode the flags ask for; with none, the layout on a terminal and the plain strokes
    /// when the output is piped or redirected.
    #[must_use]
    #[allow(clippy::fn_params_excessive_bools)]
    pub const fn pick(tsv: bool, strokes: bool, pretty: bool, stdout_is_terminal: bool) -> Self {
        if tsv {
            Self::Tsv
        } else if strokes {
            Self::Strokes
        } else if pretty || stdout_is_terminal {
            Self::Pretty
        } else {
            Self::Strokes
        }
    }
}

const MISSING: &str = "?";

/// The mark shown before a piece's words in the layout.
const fn word_mark(outline: Option<&Outline>) -> &'static str {
    match outline {
        None => "",
        Some(o) if o.borrowed => "&",
        Some(o) => match o.kind {
            Kind::Composed => "+",
            Kind::Spelled => "~",
            Kind::Grammar => "=",
            _ => "",
        },
    }
}

/// The outline column of a piece.
fn shown(piece: &Piece) -> &str {
    piece.outline.as_ref().map_or(MISSING, |o| o.shown.as_str())
}

/// The outlines of each paragraph, a line each.
#[must_use]
pub fn strokes_text(paragraphs: &[Vec<Piece>]) -> String {
    let mut out = String::new();
    for pieces in paragraphs {
        out.push_str(&pieces.iter().map(shown).collect::<Vec<_>>().join(" "));
        out.push('\n');
    }
    out
}

/// A `words<TAB>outline` row per piece, a blank line between paragraphs.
#[must_use]
pub fn tsv_text(paragraphs: &[Vec<Piece>]) -> String {
    let mut out = String::new();
    for (n, pieces) in paragraphs.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        for piece in pieces {
            let _ = writeln!(out, "{}\t{}", piece.words, shown(piece));
        }
    }
    out
}

/// The pieces of each paragraph as columns, the outline above the words it types, wrapped at
/// `width`; a blank line between paragraphs, and the legend of the marks used.
#[must_use]
pub fn pretty_text(paragraphs: &[Vec<Piece>], width: usize) -> String {
    let mut out = String::new();
    let mut used = [false; 8];
    for (n, pieces) in paragraphs.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let (mut top, mut bottom) = (String::new(), String::new());
        for piece in pieces {
            let mark = if piece.caps_unwritten { "!" } else { word_mark(piece.outline.as_ref()) };
            for (at, m) in ["+", "~", "=", "&", "!"].iter().enumerate() {
                used[at] |= mark == *m;
            }
            used[5] |= piece.outline.is_none();
            used[6] |= piece.outline.as_ref().is_some_and(|o| o.kind == Kind::Capital);
            used[7] |= piece.outline.as_ref().is_some_and(|o| o.kind == Kind::Upper);
            let upper = shown(piece);
            let lower = format!("{mark}{}", piece.words);
            let column = upper.chars().count().max(lower.chars().count());
            let line = top.chars().count();
            if line > 0 && line + 1 + column > width {
                let _ = writeln!(out, "{}\n{}", top.trim_end(), bottom.trim_end());
                top.clear();
                bottom.clear();
            }
            if !top.is_empty() {
                top.push(' ');
                bottom.push(' ');
            }
            let _ = write!(top, "{upper:<column$}");
            let _ = write!(bottom, "{lower:<column$}");
        }
        if !top.is_empty() {
            let _ = writeln!(out, "{}\n{}", top.trim_end(), bottom.trim_end());
        }
    }
    let legend: Vec<&str> = [
        "+ composed from entries",
        "~ fingerspelled",
        "= phrasing grammar",
        "& stroke borrowed from Plover",
        "! in capitals, but the theory has no stroke for capitals: typed lowercase",
        "? not found",
        "^ the stroke that capitalizes the next word",
        "^^ the stroke that writes the next word in capitals",
    ]
    .into_iter()
    .zip(used)
    .filter_map(|(text, on)| on.then_some(text))
    .collect();
    if !legend.is_empty() {
        let _ = writeln!(out, "\n({})", legend.join("; "));
    }
    out
}

/// The figures of a translation, for the summary.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub words: usize,
    pub strokes: usize,
    pub pieces: usize,
    /// Dictionary phrases and the words they cover
    pub phrases: (usize, usize),
    /// Grammar strokes and the words they cover
    pub grammar: (usize, usize),
    pub composed: usize,
    pub spelled: usize,
    pub capitals: usize,
    pub borrowed: usize,
    /// Pieces in capitals typed lowercase (no uppercase stroke)
    pub caps_unwritten: usize,
    /// The words and marks nothing types, each once, in order
    pub missing: Vec<String>,
}

impl Summary {
    #[must_use]
    pub fn of(paragraphs: &[Vec<Piece>]) -> Self {
        let mut s = Self::default();
        for piece in paragraphs.iter().flatten() {
            s.words += piece.covers;
            s.pieces += 1;
            let Some(o) = &piece.outline else {
                if !s.missing.contains(&piece.words) {
                    s.missing.push(piece.words.clone());
                }
                continue;
            };
            s.strokes += o.strokes;
            s.borrowed += usize::from(o.borrowed);
            s.caps_unwritten += usize::from(piece.caps_unwritten);
            match o.kind {
                Kind::Phrase => s.phrases = (s.phrases.0 + 1, s.phrases.1 + piece.covers),
                Kind::Grammar => s.grammar = (s.grammar.0 + 1, s.grammar.1 + piece.covers),
                Kind::Composed => s.composed += 1,
                Kind::Spelled => s.spelled += 1,
                Kind::Capital | Kind::Upper => s.capitals += 1,
                Kind::Word | Kind::Punct => {}
            }
        }
        s
    }

    /// The summary as printed, for `theory`.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn text(&self, theory: &str) -> String {
        let per = |a: usize, b: usize| if b == 0 { 0.0 } else { a as f64 / b as f64 };
        let mut out = format!(
            "{theory}: {} words in {} strokes ({:.2} strokes a word, {:.2} words a stroke), {} pieces\n",
            self.words,
            self.strokes,
            per(self.strokes, self.words),
            per(self.words, self.strokes),
            self.pieces
        );
        let _ = writeln!(
            out,
            "  phrases {} ({} words), grammar {} ({} words), composed {}, fingerspelled {}, capital strokes {}, capitals unwritten {}, borrowed from Plover {}, not found (?) {}",
            self.phrases.0,
            self.phrases.1,
            self.grammar.0,
            self.grammar.1,
            self.composed,
            self.spelled,
            self.capitals,
            self.caps_unwritten,
            self.borrowed,
            self.missing.len()
        );
        if !self.missing.is_empty() {
            let _ = writeln!(out, "  not found (?): {}", self.missing.join(", "));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small dictionary in Plover's shape.
    fn plover() -> Plain {
        let entries = [
            ("TH", "this"),
            ("S", "is"),
            ("AEU", "a"),
            ("TEFT", "test"),
            ("TO", "to"),
            ("-T", "the"),
            ("TOT", "to the"),
            ("TPH", "in"),
            ("TPH-T", "in the"),
            ("AZ", "as"),
            ("WEL", "well"),
            ("SWELS", "as well as"),
            ("STOR", "store"),
            ("RUPB", "run"),
            ("-G", "{^ing}"),
            ("-S", "{^s}"),
            ("PARS", "Paris"),
            ("TP-PL", "{.}"),
            ("KW-BG", "{,}"),
            ("KPA", "{}{-|}"),
            ("A*", "{>}{&a}"),
            ("PW*", "{>}{&b}"),
            ("KR*", "{>}{&c}"),
            ("KW-GS", "{~|\"^}"),
            ("KR-GS", "{^~|\"}"),
            ("TKPWO", "go"),
            ("WEPBT", "went"),
            ("H-PB", "{^-^}"),
            ("SA/RA", "Sarah"),
            ("TKR-FPLT", "Dr."),
            ("SPH*EUT", "Smith"),
            ("HE", "he"),
            ("KAT", "cat"),
            ("ETS", "etc."),
            ("KPA*L", "{<}"),
            ("TP-BG", "{!}"),
        ];
        let dict: BTreeMap<String, String> = entries.iter().map(|(o, t)| ((*o).to_owned(), (*t).to_owned())).collect();
        Plain::from_dictionary(&dict)
    }

    fn outlines(pieces: &[Piece]) -> Vec<&str> {
        pieces.iter().map(shown).collect()
    }

    #[test]
    fn paragraphs_join_their_lines_and_part_on_blank_lines() {
        assert_eq!(paragraphs("one\ntwo\n\n\nthree\n"), vec!["one two", "three"]);
    }

    #[test]
    fn the_tokenizer_keeps_inner_apostrophes_hyphens_and_decimals() {
        let t = tokens("Don\u{2019}t stop\u{2014}it\u{2019}s well-known, 3.5 \u{201c}yes\u{201d}...");
        let w = |s: &str| Token::Word(s.to_owned());
        let p = |s: &str, o: bool| Token::Punct(s.to_owned(), o);
        assert_eq!(
            t,
            vec![w("Don't"), w("stop"), p("--", false), w("it's"), w("well-known"), p(",", false), w("3.5"), p("\"", true), w("yes"), p("\"", false), p("...", false)]
        );
    }

    #[test]
    fn a_phrase_entry_takes_its_words_in_one_stroke() {
        let pieces = segment(&plover(), &["this", "is", "as", "well", "as", "in", "the", "store"], false);
        assert_eq!(outlines(&pieces), vec!["TH", "S", "SWELS", "TPH-T", "STOR"]);
        assert_eq!(pieces[2].covers, 3);
    }

    #[test]
    fn phrases_are_exact_entries_only() {
        // `to the test` is no entry: `to the` and `test`, never anything fuzzier
        let pieces = segment(&plover(), &["to", "the", "test"], false);
        assert_eq!(outlines(&pieces), vec!["TOT", "TEFT"]);
    }

    #[test]
    fn a_missing_word_is_composed_then_spelled_then_marked() {
        let theory = plover();
        let composed = theory.word("running").unwrap();
        assert_eq!((composed.shown.as_str(), composed.kind), ("RUPB/-G", Kind::Composed));
        assert_eq!(theory.word("stores").unwrap().shown, "STOR/-S");
        assert_eq!(theory.word("storing").unwrap().shown, "STOR/-G", "the e the suffix took off");
        assert_eq!(theory.word("go-went").unwrap().shown, "TKPWO/H-PB/WEPBT");
        // no fingerspelling by default: a word nothing writes is `?`, letters or not
        assert!(theory.word("cab").is_none());
        assert!(theory.number("1952").is_none());
        let pieces = segment(&theory, &["cab"], false);
        assert_eq!(outlines(&pieces), vec!["?"]);
        assert_eq!(Summary::of(&[pieces]).missing, vec!["cab".to_owned()]);
        // `--spell` asks for it
        let spelling = plover().spelling(true);
        let spelled = spelling.word("cab").unwrap();
        assert_eq!((spelled.shown.as_str(), spelled.kind), ("KR*/A*/PW*", Kind::Spelled));
        assert!(spelling.word("xyz").is_none(), "no letter strokes for x, y, z");
    }

    #[test]
    fn a_theory_lacking_letters_borrows_none_unless_spelling() {
        let dict: BTreeMap<String, String> = std::iter::once(("TH".to_owned(), "this".to_owned())).collect();
        assert!(Plain::from_dictionary(&dict).with_fallback(plover()).word("cab").is_none());
        let spelled = Plain::from_dictionary(&dict).with_fallback(plover()).spelling(true).word("cab").unwrap();
        assert!(spelled.borrowed);
    }

    #[test]
    fn a_lowercase_name_takes_its_capitalized_entry() {
        let pieces = segment(&plover(), &["hello", "sarah"], false);
        assert_eq!(outlines(&pieces), vec!["?", "SA/RA"]);
    }

    #[test]
    fn an_abbreviation_keeps_its_period_and_ends_no_sentence() {
        let (pieces, _) = translate_paragraph(&plover(), "this is Dr. Smith, the cat etc. the end.", true);
        assert_eq!(outlines(&pieces), vec!["TH", "S", "TKR-FPLT", "SPH*EUT", "KW-BG", "-T", "KAT", "ETS", "-T", "?", "TP-PL"]);
        // `test.` is no entry: the word and the period stay two
        let (pieces, free) = translate_paragraph(&plover(), "a test.", true);
        assert_eq!(outlines(&pieces), vec!["AEU", "TEFT", "TP-PL"]);
        assert!(free);
    }

    #[test]
    fn words_in_capitals_are_their_lowercase_entries_behind_the_uppercase_stroke() {
        let (pieces, _) = translate_paragraph(&plover(), "HE is AS WELL AS this", true);
        assert_eq!(outlines(&pieces), vec!["KPA*L", "HE", "S", "KPA*L", "SWELS", "TH"]);
        // no `{<}` in the dictionary: still found, flagged as typed lowercase
        let dict: BTreeMap<String, String> = [("HE", "he"), ("SWELS", "as well as")].iter().map(|(o, t)| ((*o).to_owned(), (*t).to_owned())).collect();
        let bare = Plain::from_dictionary(&dict);
        let (pieces, _) = translate_paragraph(&bare, "HE AS WELL AS", true);
        assert_eq!(outlines(&pieces), vec!["HE", "SWELS"]);
        assert!(pieces.iter().all(|p| p.caps_unwritten));
        assert_eq!(Summary::of(std::slice::from_ref(&pieces)).caps_unwritten, 2);
        assert!(pretty_text(&[pieces], 100).contains("!HE"));
    }

    #[test]
    fn capitals_cost_nothing_only_after_a_sentence_end() {
        // the first word of the text pays; after `.`, `?` or `!` it is free
        let pages = translate(&plover(), "The test. The test! The cat");
        assert_eq!(outlines(&pages[0]), vec!["KPA", "-T", "TEFT", "TP-PL", "-T", "TEFT", "TP-BG", "-T", "KAT"]);
        // a paragraph after one that ended in `.` starts free; after one that did not, it pays
        let pages = translate(&plover(), "a test.\n\nThe cat,\n\nThe cat");
        assert_eq!(outlines(&pages[1]), vec!["-T", "KAT", "KW-BG"]);
        assert_eq!(outlines(&pages[2]), vec!["KPA", "-T", "KAT"]);
    }

    #[test]
    fn a_capital_after_punctuation_still_finds_the_word() {
        // `"The cat,"` mid-sentence: the quote, the capitalize stroke and the lowercase entry
        let (pieces, _) = translate_paragraph(&plover(), "this \u{201c}The cat,\u{201d} this", false);
        assert_eq!(outlines(&pieces), vec!["TH", "KW-GS", "KPA", "-T", "KAT", "KW-BG", "KR-GS", "TH"]);
        assert!(pieces.iter().all(|p| p.outline.is_some()));
    }

    #[test]
    fn punctuation_capitalizes_the_next_sentence_for_free() {
        let (pieces, free) = translate_paragraph(&plover(), "This is a test. This is a test", false);
        // the first word of the text needs the capitalize stroke; after `{.}` it is free
        assert_eq!(outlines(&pieces), vec!["KPA", "TH", "S", "AEU", "TEFT", "TP-PL", "TH", "S", "AEU", "TEFT"]);
        assert!(!free);
        let (_, free) = translate_paragraph(&plover(), "a test.", false);
        assert!(free, "the next paragraph starts capitalized");
    }

    #[test]
    fn a_capital_mid_sentence_takes_the_exact_entry_else_the_capitalize_stroke() {
        let pieces = segment(&plover(), &["this", "is", "Paris"], false);
        assert_eq!(outlines(&pieces), vec!["TH", "S", "PARS"]);
        let pieces = segment(&plover(), &["this", "is", "The", "test"], false);
        assert_eq!(outlines(&pieces), vec!["TH", "S", "KPA", "-T", "TEFT"]);
        // a capitalized phrase start mid-sentence: the stroke, then the lowercase phrase
        let pieces = segment(&plover(), &["this", "In", "the"], false);
        assert_eq!(outlines(&pieces), vec!["TH", "KPA", "TPH-T"]);
    }

    #[test]
    fn quotes_open_and_close_by_where_they_stand() {
        let theory = plover();
        let (pieces, _) = translate_paragraph(&theory, "\u{201c}this\u{201d}, a test.", true);
        assert_eq!(outlines(&pieces), vec!["KW-GS", "TH", "KR-GS", "KW-BG", "AEU", "TEFT", "TP-PL"]);
        // a closing quote after a sentence's end keeps the next word's capital free
        let (pieces, _) = translate_paragraph(&theory, "a test.\u{201d} This", true);
        assert_eq!(outlines(&pieces), vec!["AEU", "TEFT", "TP-PL", "KR-GS", "TH"]);
    }

    #[test]
    fn a_theory_lacking_marks_borrows_plovers_and_says_so() {
        let dict: BTreeMap<String, String> = [("TH", "this"), ("-FPLT", "{^.}{-|}")].iter().map(|(o, t)| ((*o).to_owned(), (*t).to_owned())).collect();
        let theory = Plain::from_dictionary(&dict).with_fallback(plover());
        let (pieces, free) = translate_paragraph(&theory, "this, this.", true);
        assert_eq!(outlines(&pieces), vec!["TH", "KW-BG", "TH", "-FPLT"]);
        assert!(pieces[1].outline.as_ref().is_some_and(|o| o.borrowed));
        assert!(!pieces[3].outline.as_ref().is_some_and(|o| o.borrowed));
        assert!(free, "`{{^.}}{{-|}}` capitalizes");
    }

    #[test]
    fn piped_output_is_plain_strokes_unless_asked() {
        assert_eq!(Mode::pick(false, false, false, false), Mode::Strokes);
        assert_eq!(Mode::pick(false, false, false, true), Mode::Pretty);
        assert_eq!(Mode::pick(false, false, true, false), Mode::Pretty);
        assert_eq!(Mode::pick(false, true, false, true), Mode::Strokes);
        assert_eq!(Mode::pick(true, false, false, true), Mode::Tsv);
        let (pieces, _) = translate_paragraph(&plover().spelling(true), "this xyz cab.", true);
        let text = strokes_text(&[pieces]);
        // no marks, no words: the outlines, `?` for what nothing types
        assert_eq!(text, "TH ? KR*/A*/PW* TP-PL\n");
    }

    #[test]
    fn the_layout_aligns_columns_and_wraps() {
        let (pieces, _) = translate_paragraph(&plover().spelling(true), "this is as well as cab", true);
        let text = pretty_text(std::slice::from_ref(&pieces), 100);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "TH   S  SWELS      KR*/A*/PW*");
        assert_eq!(lines[1], "this is as well as ~cab");
        assert!(text.contains("~ fingerspelled"));
        let (missing, _) = translate_paragraph(&plover(), "this xyz", true);
        let text = pretty_text(&[missing], 100);
        assert_eq!(text.lines().take(2).collect::<Vec<_>>(), ["TH   ?", "this xyz"]);
        assert!(text.contains("? not found"));
        let narrow = pretty_text(&[pieces], 12);
        let lines: Vec<&str> = narrow.lines().collect();
        assert_eq!(&lines[..4], ["TH   S", "this is", "SWELS", "as well as"]);
    }

    #[test]
    fn the_summary_counts_words_strokes_and_misses() {
        let (pieces, _) = translate_paragraph(&plover(), "this is as well as xyz.", true);
        let s = Summary::of(&[pieces]);
        assert_eq!((s.words, s.strokes, s.phrases, s.missing.clone()), (6, 4, (1, 3), vec!["xyz".to_owned()]));
        assert!(s.text("plover").contains("6 words in 4 strokes"));
        assert!(s.text("plover").contains("not found (?): xyz"));
    }

    fn files(source: Source) -> BTreeMap<String, String> {
        match source {
            Source::Files { dictionary, .. } => dictionary,
            Source::Lyk => panic!("not files"),
        }
    }

    fn values(all: &[&str]) -> Vec<String> {
        all.iter().map(|v| (*v).to_owned()).collect()
    }

    #[test]
    fn a_theory_value_is_a_file_a_folder_or_a_name() {
        let dir = crate::test_dir::TestDir::new("lyk-translate-theory");
        let data = dir.join("data");
        std::fs::create_dir_all(data.join("dictionaries")).unwrap();
        std::fs::write(data.join("dictionaries/theory-tiny.json"), r#"{"TH": "this", "S": "is"}"#).unwrap();
        let folder = dir.join("mine");
        std::fs::create_dir_all(&folder).unwrap();
        // file-name order: a.json, b.RTF, c.json; a later file overrides an earlier one
        std::fs::write(folder.join("a.json"), r#"{"TH": "that", "KAT": "cat"}"#).unwrap();
        std::fs::write(folder.join("b.RTF"), "{\\rtf1\\ansi{\\*\\cxs KAT}feline\r\n{\\*\\cxs TKOG}dog\r\n}").unwrap();
        std::fs::write(folder.join("c.json"), r#"{"TH": "thus"}"#).unwrap();
        std::fs::write(folder.join("d.json"), r#"{"not": ["a", "dictionary"]}"#).unwrap();
        std::fs::write(folder.join("notes.txt"), "ignored").unwrap();
        let mut notes = Vec::new();

        // a name
        let tiny = files(resolve(&values(&["tiny"]), &data, &mut notes).unwrap());
        assert_eq!(tiny.get("TH").map(String::as_str), Some("this"));
        // one file
        let one = files(resolve(&values(&[folder.join("a.json").to_str().unwrap()]), &data, &mut notes).unwrap());
        assert_eq!(one.len(), 2);
        // a folder: every .json and .rtf (any case), merged in file-name order; the bad JSON is
        // skipped with a note
        let all = files(resolve(&values(&[folder.to_str().unwrap()]), &data, &mut notes).unwrap());
        assert_eq!(all.get("TH").map(String::as_str), Some("thus"));
        assert_eq!(all.get("KAT").map(String::as_str), Some("feline"), "the RTF file overrides a.json");
        assert_eq!(all.get("TKOG").map(String::as_str), Some("dog"));
        assert!(notes.iter().any(|n| n.contains("d.json")), "{notes:?}");
        // several values, left to right: the name over the folder
        let both = files(resolve(&values(&[folder.to_str().unwrap(), "tiny"]), &data, &mut notes).unwrap());
        assert_eq!(both.get("TH").map(String::as_str), Some("this"));
        assert_eq!(both.get("KAT").map(String::as_str), Some("feline"));
        // a bad file named on its own is an error, not a note
        assert!(resolve(&values(&[folder.join("d.json").to_str().unwrap()]), &data, &mut notes).is_err());
        // an unknown name lists the names and says paths work
        let err = resolve(&values(&["nope"]), &data, &mut notes).unwrap_err().to_string();
        assert!(err.contains("tiny") && err.contains("lyk") && err.contains("folder"), "{err}");
        // lyk is the built dictionary and stands alone
        assert!(matches!(resolve(&values(&["lyk"]), &data, &mut notes).unwrap(), Source::Lyk));
        assert!(resolve(&values(&["lyk", "tiny"]), &data, &mut notes).is_err());
    }

    #[test]
    fn punctuation_text_reduces_to_its_mark() {
        assert_eq!(punct_core("{^.}{-|}").as_deref(), Some("."));
        assert_eq!(punct_core("{~|\"^}").as_deref(), Some("\""));
        assert_eq!(punct_core("{^^--}").as_deref(), Some("--"));
        assert_eq!(punct_core("{:surround:next:'}"), None);
        // a sentence's end prefers the form that capitalizes, a comma the one that does not
        assert!(punct_fit("{^.}{-|}", ".", false) < punct_fit("{&.}", ".", false));
        assert!(punct_fit("{^,}", ",", false) < punct_fit("{^,^}", ",", false));
    }
}
