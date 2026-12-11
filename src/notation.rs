//! The short notation: how a stroke is written for people, key groups as the one letter they
//! stand for (`TPHAEPL` is `NAEM`, `TPHROUR` is `FLOUR`), vowels and the star as they are, `#`
//! and letters for a number-key stroke. Every outline is written in it: as its known split where
//! there is one (`"NĪT": "night"`), else as the table reads its keys (`"NAEM": "enemy"`), and raw
//! only where no spelling with the aliases reads back as the same keys. See
//! `site/reference/notation.json`.
//!
//! The aliases come from the rules' own sound tables (`[onset]` and `[coda]` of
//! `rules/plover.toml`): every chord of two keys or more that writes one sound is written as that
//! sound's letter (`TPH` N, `-PB` N, `SKWR` J). A run of keys is read from its lowest key: the
//! longest alias starting there whose keys are all down, else the key's own letter. Where that
//! reading is not how the run's sounds usually split (`TPHR` is F + L far more often than N + R),
//! a compound alias (`TPHR` FL) is added, chosen by [`measure`] from the outlines the rules wrote
//! for the built dictionary. Each outline's own split is the one the generator recorded as it
//! wrote it (`crate::generate::split`), else what the solver's chord tables attribute; one that
//! splits another way than the table reads it is spelled its own way ([`Notation::outlines`]).
//!
//! `build` writes the table as keymux's notation file ([`FILE`], `"spelled": "keys"`), which
//! `deploy` ships into the steno folder, and spells the dictionary keys with it
//! ([`Notation::key_with`]); keymux and every reader of `out/lyk` read the keys back with it.

use crate::rules::{Rules, Syllable};
use crate::stroke::Stroke;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

/// keymux's notation file, written by `build` and shipped by `deploy`: hidden, so keymux never
/// reads it as a dictionary.
pub const FILE: &str = ".keymux-notation.json";

/// The number key's bit.
const NUMBER: u32 = 1;

/// One alias: the keys of a chord and the letters it is written as.
pub type Alias = (u32, String);

/// The short notation: the aliases of each hand and of the vowel keys, the outlines written their
/// own way, and the outlines whose sounds split as the table reads them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notation {
    pub left: Vec<Alias>,
    pub right: Vec<Alias>,
    /// The vowel chords written as one mark (`AOEU` is `Ī`): the vowel keys alone, never the star
    pub middle: Vec<Alias>,
    /// Raw outline -> short outline, for outlines whose sounds split another way than the table
    pub outlines: BTreeMap<String, String>,
    /// Raw outlines whose every stroke's sounds split exactly as the table writes it: with
    /// [`Self::outlines`], the outlines whose split is known (keymux fuses a known split's groups
    /// on its keyboard diagram, and only a known one)
    pub agree: BTreeSet<String>,
}

/// The vowel marks: each vowel chord lyk writes as one sound, as the standard single character
/// for that sound where one exists (the dictionary macron for the long vowels, the American
/// Heritage `ô` for *aw*, the Merriam-Webster `ü` for the *oo* of *food*), else the dictionary
/// respelling (`OI`). A chord that writes a sound other than its mark's is written as
/// [`SOUND_MARKS`] says.
/// `OU` (*ow*) is already its respelling and `EU` the short *i* is `I`; the single vowels and `AE`
/// stay as their keys (see `site/reference/notation.json`).
pub const VOWEL_MARKS: [(&str, &str); 9] = [
    ("EU", "I"),
    ("AEU", "Ā"),
    ("AOE", "Ē"),
    ("AOEU", "Ī"),
    ("OE", "Ō"),
    ("AOU", "Ū"),
    ("AU", "Ô"),
    ("AO", "Ü"),
    ("OEU", "OI"),
];

/// Chords of two or more sounds written as one standard letter or their sounds' letters: `-GS` is
/// the *shun* of `-tion` (`ŠN`), `-BGS` the *ks* of `tax` (`X`: every stroke lyk writes from a
/// word's sounds with `-BGS` is K and S, none is *kshun*), `-GTS` a `T` struck inside the *shun*
/// chord (`notation` `TPHAEUGTS`, `NĀTŠN`). Raw keys, the letters, the sounds they stand for.
/// `-FRB` is the *rv* of `serve` (the `R` the vowel's, the `V` the chord's: `RV`), and `KP` the
/// *x* of the `ex-` prefix (`X`, the letter English writes *ks* with).
pub const CLUSTERS: [(&str, &str, &str); 5] = [
    ("-GS", "ŠN", "SH N"),
    ("-BGS", "X", "K S"),
    ("-GTS", "TŠN", "T SH N"),
    ("-FRB", "RV", "R V"),
    ("KP", "X", "K S"),
];

/// Other spellings read as input for a symbol, where they read no other keys (one each): plain
/// ASCII (`SH` for `Š`), and `Ʊ` for `Ü`, the mark [`SOUND_MARKS`] writes `AO` with for the *oo*
/// of *book*. Only that `Ʊ` is ever written.
pub const ASCII: [(&str, &str); 6] = [("Š", "SH"), ("Č", "CH"), ("Ž", "ZH"), ("Ŋ", "NG"), ("Þ", "TH"), ("Ü", "Ʊ")];

/// A vowel chord written for a sound other than its mark's: the keys, the sound (`CMUdict`, no
/// stress), and how the vowel part is written instead. `AO` writes the *oo* of *food* (`Ü`), of
/// *book* (`Ʊ`, IPA) and the *oh* of a word spelled `oa` (its keys: no mark names it).
pub const SOUND_MARKS: [(&str, &str, &str); 2] = [("AO", "UH", "Ʊ"), ("AO", "OW", "AO")];

/// How the vowel keys `vowels` are written when they stand for `sound`, where [`SOUND_MARKS`]
/// gives a mark of its own.
fn sound_mark(vowels: u32, sound: &str) -> Option<&'static str> {
    let base: String = sound.split('.').next().unwrap_or(sound).chars().filter(char::is_ascii_alphabetic).collect();
    SOUND_MARKS
        .iter()
        .find(|(keys, s, _)| *s == base && Stroke::parse(keys).is_some_and(|k| k.0 == vowels))
        .map(|(_, _, mark)| *mark)
}

/// The letter a sound is written as: one capital each, a mark on a familiar letter where no plain
/// letter fits (`Š` *sh*, `Č` *ch*, `Ž` *zh*, `Ŋ` *ng*, `Þ` *th* and *dh*), `J` for *j*, `H` for
/// `HH`. A spelling variant (`W.wh`) is the sound's own letter too. `None` for a sound with none.
fn letters(sound: &str) -> Option<&'static str> {
    let base = sound.split('.').next().unwrap_or(sound);
    Some(match base {
        "P" => "P",
        "B" => "B",
        "T" => "T",
        "D" => "D",
        "K" => "K",
        "G" => "G",
        "M" => "M",
        "N" => "N",
        "NG" => "Ŋ",
        "F" => "F",
        "V" => "V",
        "TH" | "DH" => "Þ",
        "S" => "S",
        "Z" => "Z",
        "SH" => "Š",
        "ZH" => "Ž",
        "JH" => "J",
        "CH" => "Č",
        "HH" => "H",
        "L" => "L",
        "R" => "R",
        "W" => "W",
        "Y" => "Y",
        _ => return None,
    })
}

/// A sound whose chord takes the `R` of its spelling (`V.rv`, `CH.rch`) written as `R` and its
/// letter (`RV`, `RČ`).
fn respelled(sound: &str) -> Option<String> {
    let (base, spelling) = sound.split_once('.')?;
    let letter = letters(base)?;
    spelling.starts_with('r').then(|| format!("R{letter}"))
}

/// The raw letters of a chord's keys, without the `-` of the right hand.
fn raw(bits: u32) -> String {
    Stroke(bits).to_string().replace('-', "")
}

/// Each hand's aliases from the rules' sound tables: a chord of two keys or more (the star
/// aside) written as its sound's letter, where that differs from the keys' own; then the
/// [`CLUSTERS`]. Sounds are taken in a fixed order, so a chord two sounds share (`SKWR`, *j* and
/// *zh*) is the first one's.
#[must_use]
pub fn base(rules: &Rules) -> (Vec<Alias>, Vec<Alias>) {
    let order = [
        "P", "B", "T", "D", "K", "G", "M", "N", "NG", "F", "V", "TH", "DH", "S", "Z", "SH", "CH", "JH", "ZH", "HH",
        "L", "R", "W", "Y",
    ];
    let hand = |table: &HashMap<String, Stroke>, mask: u32| -> Vec<Alias> {
        let mut out: Vec<Alias> = Vec::new();
        for sound in order {
            let (Some(stroke), Some(text)) = (table.get(sound), letters(sound)) else { continue };
            if stroke.0 & Stroke::STAR != 0 || stroke.0 & !mask != 0 || stroke.0.count_ones() < 2 {
                continue;
            }
            if raw(stroke.0) == text || out.iter().any(|(bits, _)| *bits == stroke.0) {
                continue;
            }
            // A letter already taken by another chord would read back as two chords
            if out.iter().any(|(_, t)| t == text) {
                continue;
            }
            out.push((stroke.0, text.to_owned()));
        }
        out
    };
    let (mut left, mut right) = (hand(rules.onset_table(), Stroke::LEFT), hand(rules.coda_table(), Stroke::RIGHT));
    for (keys, text, _) in CLUSTERS {
        let Some(stroke) = Stroke::parse(keys) else { continue };
        let hand = if stroke.0 & Stroke::LEFT != 0 { &mut left } else { &mut right };
        if !hand.iter().any(|(b, t)| *b == stroke.0 || t == text) {
            hand.push((stroke.0, text.to_owned()));
        }
    }
    (left, right)
}

/// An outline as a rules file writes it (`rules/memorized.toml`, the set briefs of
/// `rules/briefs.toml`, `rules/names.toml`): raw keys when the text is exactly raw notation, else
/// the short notation read with the base aliases of `rules` and the vowel marks alone ([`base`]),
/// else raw keys read leniently. Never the built table: a rules file reads the same before any
/// build and whatever compounds a build measured, which only ever respell the same keys
/// (`TPHR` is `FL`, F then L).
#[must_use]
pub fn parse_rules_outline(rules: &Rules, text: &str) -> Option<Vec<Stroke>> {
    let (left, right) = base(rules);
    let table = Notation { left, right, middle: vowel_marks(), ..Notation::default() };
    let reader = table.reader();
    text.split('/').map(|part| table.parse_stroke_with(&reader, part.trim())).collect()
}

/// `outline` spelled as a rules file writes it ([`parse_rules_outline`] reads it back to the same
/// keys): every chord a base alias of `rules` names written as its letter, the vowel marks, the
/// other keys as themselves. Where several splits read the same keys (`PHR`: M + R, or P + L), the
/// one whose letters best follow `text`'s spelling; `X` only for a text with an x. A stroke no
/// split reads back the same way (the number bar, a spelling stroke) stays raw.
#[must_use]
pub fn alias_spelling(rules: &Rules, outline: &[Stroke], text: &str) -> String {
    let wants_x = text.to_lowercase().contains('x');
    let (left, right) = base(rules);
    let keep = |aliases: Vec<Alias>| -> Vec<Alias> { aliases.into_iter().filter(|(_, t)| wants_x || t != "X").collect() };
    let (left, right, marks) = (keep(left), keep(right), vowel_marks());
    let target = folded(text);
    outline
        .iter()
        .map(|stroke| {
            let raw = stroke.to_string();
            let keys = stroke.0 & (Stroke::LEFT | Stroke::VOWELS | Stroke::STAR | Stroke::RIGHT);
            if keys == 0 || stroke.0 & !(keys | Stroke::JOIN) != 0 {
                return raw;
            }
            let join = if stroke.0 & Stroke::JOIN != 0 { "+" } else { "" };
            let vowels = keys & Stroke::VOWELS;
            let star = if keys & Stroke::STAR != 0 { "*" } else { "" };
            let middle = if let Some((_, mark)) = marks.iter().find(|(bits, _)| *bits == vowels && vowels != 0) {
                format!("{mark}{star}")
            } else {
                let letter = |key: &'static str| -> &'static str { Stroke::parse(key).filter(|k| vowels & k.0 != 0).map_or("", |_| key) };
                format!("{}{}{star}{}{}", letter("A"), letter("O"), letter("E"), letter("U"))
            };
            let mut best: Option<((usize, std::cmp::Reverse<usize>), String)> = None;
            for l in splits(keys & Stroke::LEFT, &left) {
                for r in splits(keys & Stroke::RIGHT, &right) {
                    let dash = if middle.is_empty() && !r.is_empty() { "-" } else { "" };
                    let text = format!("{l}{middle}{dash}{r}");
                    if parse_rules_outline(rules, &text) != Some(vec![Stroke(keys)]) {
                        continue;
                    }
                    let score = (common_letters(&folded(&text), &target), std::cmp::Reverse(text.chars().count()));
                    if best.as_ref().is_none_or(|(b, _)| score > *b) {
                        best = Some((score, text));
                    }
                }
            }
            best.map_or(raw, |(_, text)| format!("{join}{text}"))
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Every way to write the keys `bits` of one hand, from its lowest key: an alias of `aliases` whose
/// lowest key it is and whose keys are all down, or the key's own letter.
fn splits(bits: u32, aliases: &[Alias]) -> Vec<String> {
    if bits == 0 {
        return vec![String::new()];
    }
    let low = bits.isolate_lowest_one();
    let letter = Stroke(low).to_string().trim_start_matches('-').to_owned();
    let mut out: Vec<String> = splits(bits & !low, aliases).into_iter().map(|rest| format!("{letter}{rest}")).collect();
    for (keys, text) in aliases.iter().filter(|(keys, _)| keys & bits == *keys && keys.isolate_lowest_one() == low) {
        out.extend(splits(bits & !keys, aliases).into_iter().map(|rest| format!("{text}{rest}")));
    }
    out
}

/// `text` as plain lowercase letters, a mark written as the letters it stands for (`Ī` i, `Č`
/// ch), for comparing a spelling with a word's.
pub fn folded(text: &str) -> Vec<char> {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            'Ī' | 'I' => out.push('i'),
            'Ē' => out.push('e'),
            'Ā' => out.push('a'),
            'Ō' | 'Ô' => out.push('o'),
            'Ū' | 'Ü' | 'Ʊ' => out.push('u'),
            'Č' => out.push_str("ch"),
            'Š' => out.push_str("sh"),
            'Þ' => out.push_str("th"),
            'Ŋ' => out.push_str("ng"),
            'Ž' => out.push_str("zh"),
            c if c.is_alphabetic() => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out.chars().collect()
}

/// How many letters of `a` appear in `b` in the same order (their longest common subsequence).
pub fn common_letters(a: &[char], b: &[char]) -> usize {
    let mut row = vec![0usize; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { diagonal + 1 } else { above.max(row[j]) };
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The vowel marks as aliases.
#[must_use]
pub fn vowel_marks() -> Vec<Alias> {
    VOWEL_MARKS.iter().filter_map(|(keys, mark)| Some((Stroke::parse(keys)?.0, (*mark).to_owned()))).collect()
}

/// The vowel keys and star written with `middle`: a chord with a mark is that mark, then the star
/// if it is down (`Ī*`); otherwise the keys as they are, in steno order (`A*`, `*EU`).
fn middle_pieces(middle: &[Alias], bits: u32) -> Vec<(u32, String)> {
    let vowels = bits & Stroke::VOWELS;
    if let Some((keys, mark)) = middle.iter().find(|(keys, _)| *keys == vowels && vowels != 0) {
        let mut out = vec![(*keys, mark.clone())];
        if bits & Stroke::STAR != 0 {
            out.push((Stroke::STAR, "*".to_owned()));
        }
        return out;
    }
    (0..32).filter(|i| bits & MIDDLE & (1 << i) != 0).map(|i| (1 << i, raw(1 << i))).collect()
}

/// A run of one hand's keys written with `aliases`, as tokens with their keys, in the order of
/// their lowest key. The plain reading ([`read_run`] without wrapping): from the lowest key left,
/// the alias with the most keys that starts there, whose keys are all still to write and with no
/// other key still to write between its lowest and highest (`SR` V is not read inside `STR`),
/// else the key's own letter; of two such aliases with as many keys, the first listed. The
/// wrapped reading lets a one-letter alias also wrap around one-letter aliases (`SR` V around
/// `KP` X: `SKPR` is `VX`, not `SXR`); it is written where it takes fewer letters than the plain
/// one. keymux's rule, so both write a stroke the same way.
fn tokens(aliases: &[Alias], bits: u32) -> Vec<(u32, String)> {
    let plain = read_run(aliases, bits, false);
    let wrapped = read_run(aliases, bits, true);
    let letters = |tokens: &[(u32, String)]| tokens.iter().map(|(_, text)| text.chars().count()).sum::<usize>();
    if letters(&wrapped) < letters(&plain) { wrapped } else { plain }
}

/// The keys between a chord's lowest and highest key, its own among them.
const fn span(keys: u32) -> u32 {
    if keys == 0 { 0 } else { (u32::MAX >> keys.leading_zeros()) & !((1u32 << keys.trailing_zeros()) - 1) }
}

/// One reading of a run of keys (see [`tokens`]): from the lowest key left, the alias with the
/// most keys that starts there and whose keys are all still to write, with no other key still to
/// write inside its span; with `wrap`, a one-letter alias may also hold such keys inside its span
/// when they, read alone (plainly), are all one-letter aliases, written after it. A contiguous
/// alias before a wrapping one of as many keys, then the first listed; else the key's own letter.
fn read_run(aliases: &[Alias], bits: u32, wrap: bool) -> Vec<(u32, String)> {
    let mut left = bits;
    let mut out: Vec<(u32, String)> = Vec::new();
    while left != 0 {
        let low = left.isolate_lowest_one();
        // (keys, whether contiguous) and the tokens: the alias, then the aliases it wraps
        let mut best: Option<((u32, bool), Vec<Alias>)> = None;
        for (keys, text) in aliases.iter().filter(|(keys, _)| keys.isolate_lowest_one() == low && keys & !left == 0) {
            let gap = left & span(*keys) & !keys;
            let mut found = vec![(*keys, text.clone())];
            if gap != 0 {
                if !wrap || text.chars().count() != 1 {
                    continue;
                }
                let inner = read_run(aliases, gap, false);
                let one_letter = |(keys, text): &(u32, String)| text.chars().count() == 1 && aliases.iter().any(|(k, _)| k == keys);
                if !inner.iter().all(one_letter) {
                    continue;
                }
                found.extend(inner);
            }
            let rank = (keys.count_ones(), gap == 0);
            if best.as_ref().is_none_or(|(b, _)| rank > *b) {
                best = Some((rank, found));
            }
        }
        for (keys, text) in best.map_or_else(|| vec![(low, raw(low))], |(_, found)| found) {
            left &= !keys;
            out.push((keys, text));
        }
    }
    out.sort_by_key(|(keys, _)| keys.trailing_zeros());
    out
}

/// A run of one hand's keys written with `aliases` (see [`tokens`]).
#[must_use]
pub fn cluster(aliases: &[Alias], bits: u32) -> String {
    tokens(aliases, bits).into_iter().map(|(_, text)| text).collect()
}

/// A stroke written from its parts: the join key, `#`, the left run as `left`, the vowels and
/// star with `middle`, a `-` when nothing else parts the hands, the right run as `right`.
fn assemble(stroke: Stroke, (left, right, vowel): &Runs, middle: &[Alias]) -> String {
    let mut out = String::new();
    if stroke.0 & Stroke::JOIN != 0 {
        out.push('+');
    }
    if stroke.0 & Stroke::SPELL != 0 {
        out.push('~');
    }
    if stroke.0 & NUMBER != 0 {
        out.push('#');
    }
    if stroke.0 & Stroke::WEAK != 0 {
        out.push(Stroke::WEAK_MARK);
    }
    out.push_str(left);
    let vowels = stroke.0 & MIDDLE;
    if let Some(mark) = vowel.filter(|_| vowels & Stroke::VOWELS != 0) {
        out.push_str(mark);
        if vowels & Stroke::STAR != 0 {
            out.push('*');
        }
    } else if vowels != 0 {
        out.extend(middle_pieces(middle, vowels).into_iter().map(|(_, text)| text));
    } else if !right.is_empty() {
        out.push('-');
    }
    out.push_str(right);
    out
}

/// One piece of a written stroke: its text and the keys it stands for (`0` for the `-` that only
/// parts the hands). Joined, the pieces are the written stroke. keymux's `Piece`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub keys: u32,
}

/// One stroke in raw notation as pieces, a key each (the `-` a piece of no keys).
#[must_use]
pub fn raw_pieces(stroke: Stroke) -> Vec<Piece> {
    let text = stroke.to_string();
    let mut keys = (0..23u32).filter(|bit| stroke.0 & (1 << bit) != 0).map(|bit| 1u32 << bit);
    text.chars()
        .map(|c| {
            let keys = match c {
                '+' => Stroke::JOIN,
                '~' => Stroke::SPELL,
                Stroke::WEAK_MARK => Stroke::WEAK,
                '-' => 0,
                _ => keys.next().unwrap_or(0),
            };
            Piece { text: c.to_string(), keys }
        })
        .collect()
}

/// The vowel keys and the star, which part the hands.
const MIDDLE: u32 = Stroke::VOWELS | Stroke::STAR;

/// One hand's keys as pieces, by [`tokens`].
fn hand_pieces(aliases: &[Alias], bits: u32, out: &mut Vec<Piece>) {
    out.extend(tokens(aliases, bits).into_iter().map(|(keys, text)| Piece { text, keys }));
}

/// What one hand's text is read with: the aliases' letters and the hand's own key letters, longest
/// first (an alias before a key letter of the same length), as keymux reads it.
fn hand_tokens(aliases: &[Alias], mask: u32) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = aliases
        .iter()
        .map(|(keys, text)| (text.clone(), *keys))
        .chain((0..32).filter(|i| mask & (1 << i) != 0).map(|i| (raw(1 << i), 1 << i)))
        .collect();
    // The ASCII spellings of a symbol, behind every real token of their length, and only where no
    // alias is already spelled so
    for (symbol, ascii) in ASCII {
        if let Some((keys, _)) = aliases.iter().find(|(_, text)| text == symbol)
            && !aliases.iter().any(|(_, text)| text == ascii)
        {
            out.push((ascii.to_owned(), *keys));
        }
    }
    out.sort_by_key(|(text, _)| std::cmp::Reverse(text.chars().count()));
    out
}

/// One hand's text read greedily, longest token first, as pieces; `None` if some text is left
/// that no token reads.
fn read_hand(mut text: &str, tokens: &[(String, u32)], out: &mut Vec<Piece>) -> Option<()> {
    while !text.is_empty() {
        let (token, keys) = tokens.iter().find(|(token, _)| text.starts_with(token.as_str()))?;
        out.push(Piece { text: token.clone(), keys: *keys });
        text = &text[token.len()..];
    }
    Some(())
}

impl Notation {
    /// A stroke in the short notation, by the table alone.
    #[must_use]
    pub fn stroke(&self, stroke: Stroke) -> String {
        self.pieces(stroke).into_iter().map(|p| p.text).collect()
    }

    /// A stroke as the pieces it is written in, by the table alone: the join key, `~`, `#`, the vowel key `ə`, the
    /// left hand's tokens, each vowel and the star, a `-` when nothing else parts the hands, the
    /// right hand's tokens.
    #[must_use]
    pub fn pieces(&self, stroke: Stroke) -> Vec<Piece> {
        let bits = stroke.0;
        let mut out = Vec::new();
        for (key, text) in [(Stroke::JOIN, "+"), (Stroke::SPELL, "~"), (NUMBER, "#"), (Stroke::WEAK, "ə")] {
            if bits & key != 0 {
                out.push(Piece { text: text.to_owned(), keys: key });
            }
        }
        hand_pieces(&self.left, bits & Stroke::LEFT, &mut out);
        if bits & MIDDLE != 0 {
            out.extend(middle_pieces(&self.middle, bits).into_iter().map(|(keys, text)| Piece { text, keys }));
        } else if bits & Stroke::RIGHT != 0 {
            out.push(Piece { text: "-".to_owned(), keys: 0 });
        }
        hand_pieces(&self.right, bits & Stroke::RIGHT, &mut out);
        out
    }

    /// An outline in the short notation: its own entry in [`Self::outlines`], else stroke by
    /// stroke as [`Self::stroke_with`] writes it (the table's reading, checked).
    #[must_use]
    pub fn outline(&self, strokes: &[Stroke]) -> String {
        self.outline_with(&self.reader(), strokes)
    }

    /// [`Self::outline`] with a [`Reader`] made beforehand.
    #[must_use]
    pub fn outline_with(&self, reader: &Reader, strokes: &[Stroke]) -> String {
        let raw = crate::stroke::render_outline(strokes);
        if let Some(short) = self.outlines.get(&raw) {
            return short.clone();
        }
        strokes.iter().map(|&s| self.stroke_with(reader, s)).collect::<Vec<_>>().join("/")
    }

    /// One stroke written with the aliases, whatever its split: the table's reading where it
    /// reads back as exactly the stroke with `reader` (raw notation first, as every reader reads
    /// it), else the spelling with the fewest characters among the other ways the aliases can
    /// group its keys ([`Self::respell`]), else raw.
    #[must_use]
    pub fn stroke_with(&self, reader: &Reader, stroke: Stroke) -> String {
        let table = self.stroke(stroke);
        if self.parse_stroke_with(reader, &table) == Some(stroke) {
            return table;
        }
        self.respell(reader, stroke).unwrap_or_else(|| stroke.to_string())
    }

    /// The shortest spelling of `stroke` that reads back as exactly it with `reader`, over every
    /// way each hand's keys can be grouped by the table's aliases ([`splits`]) and the vowel part
    /// as its mark or its keys; `None` where only the raw notation does.
    fn respell(&self, reader: &Reader, stroke: Stroke) -> Option<String> {
        let bits = stroke.0;
        let raw = stroke.to_string();
        let mut prefix = String::new();
        for (key, text) in [(Stroke::JOIN, '+'), (Stroke::SPELL, '~'), (NUMBER, '#'), (Stroke::WEAK, Stroke::WEAK_MARK)] {
            if bits & key != 0 {
                prefix.push(text);
            }
        }
        let mut middles: Vec<String> = Vec::new();
        if bits & MIDDLE != 0 {
            middles.push(middle_pieces(&self.middle, bits).into_iter().map(|(_, t)| t).collect());
            middles.push(middle_pieces(&[], bits).into_iter().map(|(_, t)| t).collect());
            middles.dedup();
        } else {
            middles.push(String::new());
        }
        let mut best: Option<String> = None;
        for l in splits(bits & Stroke::LEFT, &self.left) {
            for r in splits(bits & Stroke::RIGHT, &self.right) {
                for middle in &middles {
                    let dash = if middle.is_empty() && !r.is_empty() { "-" } else { "" };
                    let text = format!("{prefix}{l}{middle}{dash}{r}");
                    if text == raw || best.as_ref().is_some_and(|b| b.chars().count() <= text.chars().count()) {
                        continue;
                    }
                    if self.parse_stroke_with(reader, &text) == Some(stroke) {
                        best = Some(text);
                    }
                }
            }
        }
        best
    }

    /// An outline written by the table alone, known split or not: what the table names each
    /// group of keys (the measuring, the tests).
    #[must_use]
    pub fn table_outline(&self, strokes: &[Stroke]) -> String {
        strokes.iter().map(|&s| self.stroke(s)).collect::<Vec<_>>().join("/")
    }

    /// Whether an outline's split is known: written its own way, or split by its sounds as the
    /// table writes it. Any other outline (a brief, a misstroke, a stroke no entry has) is
    /// written as the table reads its keys all the same ([`Self::stroke_with`]).
    #[must_use]
    pub fn known(&self, raw: &str) -> bool {
        self.outlines.contains_key(raw) || self.agree.contains(raw)
    }

    /// An outline as each stroke's pieces: an outline written its own way ([`Self::outlines`])
    /// split as its own text reads, any other stroke by stroke as [`Self::stroke_with`] writes it.
    #[must_use]
    pub fn outline_pieces_with(&self, reader: &Reader, strokes: &[Stroke]) -> Vec<Vec<Piece>> {
        let raw = crate::stroke::render_outline(strokes);
        let own = self.outlines.get(&raw).and_then(|short| {
            let parts: Vec<&str> = short.split('/').collect();
            (parts.len() == strokes.len()).then_some(())?;
            parts
                .iter()
                .zip(strokes)
                .map(|(part, stroke)| {
                    let pieces = Self::read_short_with(reader, part)?;
                    (pieces.iter().fold(0, |a, p| a | p.keys) == stroke.0).then_some(pieces)
                })
                .collect::<Option<Vec<_>>>()
        });
        own.unwrap_or_else(|| strokes.iter().map(|&s| self.stroke_pieces_with(reader, s)).collect())
    }

    /// One stroke as the pieces [`Self::stroke_with`] writes it in.
    fn stroke_pieces_with(&self, reader: &Reader, stroke: Stroke) -> Vec<Piece> {
        let pieces = self.pieces(stroke);
        let text: String = pieces.iter().map(|p| p.text.as_str()).collect();
        if self.parse_stroke_with(reader, &text) == Some(stroke) {
            return pieces;
        }
        self.respell(reader, stroke)
            .and_then(|text| Self::read_short_with(reader, &text))
            .filter(|p| p.iter().fold(0, |a, x| a | x.keys) == stroke.0)
            .unwrap_or_else(|| raw_pieces(stroke))
    }

    /// What text is read with, made once for many readings: each hand's tokens, and the vowel
    /// part's.
    #[must_use]
    pub fn reader(&self) -> Reader {
        // The vowel keys' tokens: the marks, their other spellings (`Ʊ` for `Ü`), each vowel key,
        // the star and the `-`, longest first; the vowel part is every character of a token
        let mut middle: Vec<(String, u32)> = self.middle.iter().map(|(keys, text)| (text.clone(), *keys)).collect();
        for (symbol, ascii) in ASCII {
            if let Some((keys, _)) = self.middle.iter().find(|(_, text)| text == symbol)
                && !self.middle.iter().any(|(_, text)| text == ascii)
            {
                middle.push((ascii.to_owned(), *keys));
            }
        }
        middle.extend((0..32).filter(|i| MIDDLE & (1 << i) != 0).map(|i| (raw(1 << i), 1 << i)));
        middle.push(("-".to_owned(), 0));
        middle.sort_by_key(|(text, _)| std::cmp::Reverse(text.chars().count()));
        Reader { left: hand_tokens(&self.left, Stroke::LEFT), right: hand_tokens(&self.right, Stroke::RIGHT), middle }
    }

    /// The short form read back as pieces: `+`, `~`, `#` and the vowel key `ə` (or `'`) anywhere (each once), the left hand up
    /// to the first vowel, star or `-`, those as they are and in steno order, then the right hand,
    /// each hand read greedily, longest token first. keymux's `parse_short`.
    fn read_short_with(reader: &Reader, text: &str) -> Option<Vec<Piece>> {
        let mut out = Vec::new();
        let mut rest = String::with_capacity(text.len());
        for ch in text.chars() {
            let key = match ch {
                '+' => Stroke::JOIN,
                '~' => Stroke::SPELL,
                Stroke::WEAK_MARK | Stroke::WEAK_TYPED => Stroke::WEAK,
                '#' => NUMBER,
                _ => {
                    rest.push(ch);
                    continue;
                }
            };
            if out.iter().any(|p: &Piece| p.keys == key) {
                return None;
            }
            // The vowel key is written `ə`, however it was typed
            let text = if key == Stroke::WEAK { Stroke::WEAK_MARK.to_string() } else { ch.to_string() };
            out.push(Piece { text, keys: key });
        }
        out.sort_by_key(|p| match p.keys {
            Stroke::JOIN => 0,
            Stroke::SPELL => 1,
            NUMBER => 2,
            _ => 3,
        });
        let middle = &reader.middle;
        let is_middle = |ch: char| middle.iter().any(|(text, _)| text.contains(ch));
        let start = rest.find(is_middle).unwrap_or(rest.len());
        let end = rest[start..].find(|ch: char| !is_middle(ch)).map_or(rest.len(), |i| start + i);
        read_hand(&rest[..start], &reader.left, &mut out)?;
        // In any order, each key once: a mark and the star (`Ī*`) or the keys as they are; one `-`
        let at = out.len();
        read_hand(&rest[start..end], middle, &mut out)?;
        let mut taken = 0u32;
        let mut dashed = false;
        for piece in &out[at..] {
            if piece.keys == 0 {
                if dashed {
                    return None;
                }
                dashed = true;
            } else if piece.keys & taken != 0 {
                return None;
            }
            taken |= piece.keys;
        }
        read_hand(&rest[end..], &reader.right, &mut out)?;
        Some(out)
    }

    /// One stroke, raw or short: text that is exactly the raw notation of what it parses to is
    /// raw; otherwise the short form; otherwise the raw notation read leniently. So `TPHAEPL` and
    /// `NAEM` are the same stroke. keymux's `parse_stroke`.
    #[must_use]
    pub fn parse_stroke(&self, text: &str) -> Option<Stroke> {
        self.parse_stroke_with(&self.reader(), text)
    }

    /// [`Self::parse_stroke`] with a [`Reader`] made beforehand.
    #[must_use]
    #[allow(clippy::unused_self)]
    pub fn parse_stroke_with(&self, reader: &Reader, text: &str) -> Option<Stroke> {
        let raw = Stroke::parse(text);
        if let Some(stroke) = raw
            && stroke.to_string() == text
        {
            return Some(stroke);
        }
        let short = Self::read_short_with(reader, text).map(|pieces| Stroke(pieces.iter().fold(0, |a, p| a | p.keys)));
        // Markers alone (`ə`, `~`) are no stroke; the join key alone is the lock
        short.filter(|s| s.0 & !Stroke::MARKERS != 0 || s.0 == Stroke::JOIN).or(raw)
    }

    /// An outline, raw or short, strokes split by `/` (spaces around a `/` ignored): an outline
    /// written its own way ([`Self::outlines`]) is read back whole first, else stroke by stroke
    /// ([`Self::parse_stroke`]).
    #[must_use]
    pub fn parse_outline(&self, text: &str) -> Option<Vec<Stroke>> {
        let text = text.split('/').map(str::trim).collect::<Vec<_>>().join("/");
        if let Some((raw, _)) = self.outlines.iter().find(|(_, short)| **short == text) {
            return crate::stroke::parse_outline(raw);
        }
        text.split('/').map(|part| self.parse_stroke(part)).collect()
    }

    /// The table keymux's notation file gives ([`Self::to_json`]), read as keymux reads it: an
    /// alias whose keys are not of its hand, whose letters are not capitals or hold a vowel key's
    /// letter, or are already taken, is left out; so is an outline that does not read back.
    #[must_use]
    pub fn from_json(text: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let hand = |side: &str, mask: u32, dash: &str| -> Vec<Alias> {
            let mut out: Vec<Alias> = Vec::new();
            for (keys, letters) in value.get(side).and_then(serde_json::Value::as_object).into_iter().flatten() {
                let Some(stroke) = Stroke::parse(&format!("{dash}{keys}")).filter(|s| s.0 & !mask == 0) else { continue };
                let Some(letters) = letters.as_str().map(str::to_ascii_uppercase) else { continue };
                // Capitals (a symbol with a mark is one), none a vowel key's letter for a hand
                let usable = !letters.is_empty()
                    && letters.chars().all(|c| c.is_alphabetic() && !c.is_lowercase())
                    && (mask == Stroke::VOWELS || !letters.chars().any(|c| "AOEU".contains(c)))
                    && !out.iter().any(|(b, t)| *t == letters || *b == stroke.0);
                if usable {
                    out.push((stroke.0, letters));
                }
            }
            out
        };
        let mut notation = Self {
            left: hand("left", Stroke::LEFT, ""),
            right: hand("right", Stroke::RIGHT, "-"),
            middle: hand("middle", Stroke::VOWELS, ""),
            ..Self::default()
        };
        let mut kept = BTreeMap::new();
        let reader = notation.reader();
        for (raw, short) in value.get("outlines").and_then(serde_json::Value::as_object).into_iter().flatten() {
            let (Some(short), Some(strokes)) = (short.as_str(), crate::stroke::parse_raw_outline(raw)) else { continue };
            let back: Option<Vec<Stroke>> = short.split('/').map(|part| notation.parse_stroke_with(&reader, part.trim())).collect();
            if back.as_ref() == Some(&strokes) {
                kept.insert(raw.clone(), short.to_owned());
            }
        }
        notation.outlines = kept;
        notation.agree = value
            .get("agree")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().filter(|raw| crate::stroke::parse_raw_outline(raw).is_some()).map(str::to_owned))
            .collect();
        Some(notation)
    }

    /// Learns the known splits a dictionary's keys spell (`"NĪT": "night"`): a key that is not raw
    /// notation and reads back as an outline is that outline's split, listed in [`Self::agree`]
    /// when the table writes it so, else in [`Self::outlines`].
    pub fn learn_keys(&mut self, text: &str) {
        let Ok(map) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text) else { return };
        let reader = self.reader();
        for key in map.keys() {
            let strokes: Option<Vec<Stroke>> = key.split('/').map(|part| self.parse_stroke_with(&reader, part)).collect();
            let Some(strokes) = strokes else { continue };
            let raw = crate::stroke::render_outline(&strokes);
            if raw == *key {
                continue;
            }
            if *key == self.table_outline(&strokes) {
                self.agree.insert(raw);
            } else {
                self.outlines.insert(raw, key.clone());
            }
        }
    }

    /// The dictionary key for an outline: its known split spelled short where that reads back as
    /// exactly its strokes (raw notation first, as every reader reads a key), else each stroke
    /// as [`Self::stroke_with`] writes it: the table's reading, another grouping by the aliases,
    /// raw only where no spelling with them reads back.
    #[must_use]
    pub fn key_with(&self, reader: &Reader, strokes: &[Stroke]) -> String {
        let raw = crate::stroke::render_outline(strokes);
        if let Some(own) = self.outlines.get(&raw) {
            let back: Option<Vec<Stroke>> = own.split('/').map(|part| self.parse_stroke_with(reader, part)).collect();
            if back.as_deref() == Some(strokes) {
                return own.clone();
            }
        }
        strokes.iter().map(|&s| self.stroke_with(reader, s)).collect::<Vec<_>>().join("/")
    }

    /// keymux's notation file: `#` with letters, the symbols of each hand and of the vowel keys,
    /// the ASCII spellings read as input, `"spelled": "keys"` (the dictionary keys spell each
    /// outline: its known split, `"NĪT": "night"`, else the table's reading) and `"unknown":
    /// "table"`: a stroke no key spells and no plugin splits (a misstroke, a solver read with no
    /// groups) is written by the table too, not a key each. The outlines are not listed, their
    /// keys are their spelling, but for those whose known split is a key each where the table
    /// would group them (`"ORB": "ORB"`): a key in raw notation cannot say so.
    #[must_use]
    pub fn to_json(&self) -> String {
        let hand = |aliases: &[Alias]| -> serde_json::Map<String, serde_json::Value> {
            aliases.iter().map(|(bits, text)| (raw(*bits), serde_json::Value::String(text.clone()))).collect()
        };
        let ascii: serde_json::Map<String, serde_json::Value> =
            ASCII.iter().map(|(symbol, text)| ((*symbol).to_owned(), serde_json::Value::String((*text).to_owned()))).collect();
        let raw_splits: serde_json::Map<String, serde_json::Value> =
            self.outlines.iter().filter(|(raw, short)| raw == short).map(|(raw, _)| (raw.clone(), serde_json::Value::String(raw.clone()))).collect();
        let value = serde_json::json!({
            "number": "letters",
            "left": hand(&self.left),
            "right": hand(&self.right),
            "middle": hand(&self.middle),
            "ascii": ascii,
            "outlines": raw_splits,
            "spelled": "keys",
            "unknown": "table",
        });
        let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// The notation every outline a person reads is written in: keymux's notation file as `build`
/// wrote it beside the built dictionary (so lyk and keymux write a stroke the same way), else,
/// before any build, the base aliases of the built-in rules. Tests use the table measured on the
/// shared test dictionary, read back through its file as keymux reads it.
#[must_use]
pub fn shown() -> &'static Notation {
    SHOWN.get_or_init(load)
}

static SHOWN: std::sync::OnceLock<Notation> = std::sync::OnceLock::new();

#[cfg(not(test))]
fn load() -> Notation {
    let dir = crate::paths::built_dir();
    let mut notation = symbols().cloned().unwrap_or_else(|| {
        let (left, right) = Rules::built_in().map_or_else(|_| Default::default(), |rules| base(&rules));
        Notation { left, right, middle: vowel_marks(), ..Notation::default() }
    });
    // The known splits are the dictionary keys spelled short (the backups' are read as they are
    // shown, from their own keys: see [`shorten`])
    for role in crate::output::Role::ALL.into_iter().filter(|r| *r != crate::output::Role::Backups) {
        if let Ok(text) = std::fs::read_to_string(dir.join(role.file_name())) {
            notation.learn_keys(&text);
        }
    }
    notation
}

#[cfg(test)]
fn load() -> Notation {
    let setup = crate::dictionary_fixture::setup();
    let generated = crate::dictionary_fixture::generated();
    let entries: Vec<(String, Vec<Stroke>)> = generated.entries.iter().map(|e| (e.word.clone(), e.outline.clone())).collect();
    let measured = measure(&setup.rules, &setup.pron, &entries, Some((test_model(), &aligned_entries())), &generated.splits).notation;
    // The table read back through its file as keymux reads it, the spellings as the keys give them
    let mut notation = Notation::from_json(&measured.to_json()).unwrap_or_else(|| measured.clone());
    notation.outlines = measured.outlines;
    notation.agree = measured.agree;
    notation
}

/// The symbol table alone (keymux's notation file as `build` wrote it), for reading a dictionary
/// key spelled short: no spellings, so reading it never reads a dictionary. Tests read with the
/// measured table once it is made.
#[cfg(not(test))]
fn symbols() -> Option<&'static Notation> {
    static SYMBOLS: std::sync::OnceLock<Option<Notation>> = std::sync::OnceLock::new();
    SYMBOLS.get_or_init(|| std::fs::read_to_string(crate::paths::built_dir().join(FILE)).ok().and_then(|text| Notation::from_json(&text))).as_ref()
}

#[cfg(test)]
fn symbols() -> Option<&'static Notation> {
    SHOWN.get()
}

/// One stroke of a dictionary key or of typed text, raw or short, by the built table (see
/// [`Notation::parse_stroke`]): what [`crate::stroke::parse_outline`] reads a stroke that is not
/// exactly raw notation with. `None` when no table is built, or the text reads as no stroke.
#[must_use]
pub fn parse_short_stroke(text: &str) -> Option<Stroke> {
    let table = symbols()?;
    let reader = reader_of(table);
    Notation::read_short_with(reader, text).map(|pieces| Stroke(pieces.iter().fold(0, |a, p| a | p.keys))).filter(|s| s.0 & !Stroke::MARKERS != 0 || s.0 == Stroke::JOIN)
}

/// The [`Reader`] of the symbol table [`symbols`] gives, made once.
#[cfg(not(test))]
fn reader_of(table: &'static Notation) -> &'static Reader {
    static READER: std::sync::OnceLock<Reader> = std::sync::OnceLock::new();
    READER.get_or_init(|| table.reader())
}

#[cfg(test)]
fn reader_of(table: &'static Notation) -> &'static Reader {
    static READER: std::sync::OnceLock<Reader> = std::sync::OnceLock::new();
    READER.get_or_init(|| table.reader())
}

/// What short text is read with, made once from a table ([`Notation::reader`]): each hand's
/// tokens and the vowel part's, longest first.
#[derive(Debug, Clone)]
pub struct Reader {
    left: Vec<(String, u32)>,
    right: Vec<(String, u32)>,
    middle: Vec<(String, u32)>,
}

/// The solver's model of the shared test dictionary, as `build` packs it.
#[cfg(test)]
pub fn test_model() -> &'static crate::rules::solve::Model {
    static MODEL: std::sync::LazyLock<crate::rules::solve::Model> = std::sync::LazyLock::new(|| {
        let setup = crate::dictionary_fixture::setup();
        let lexicon = crate::rules::solve::Lexicon { pron: &setup.pron, rank: &setup.rank, spellings: &setup.spellings, bigrams: &setup.web_bigrams, common: 100_000 };
        let entries = &crate::dictionary_fixture::generated().entries;
        let blob = crate::rules::solve::pack(&setup.rules, &lexicon, &crate::rules::solve::stems(entries), None);
        crate::rules::solve::Model::load(&blob).expect("the packed blob loads")
    });
    &MODEL
}

/// The entries `build` attributes with the solver's tables: every one but the backups.
#[cfg(test)]
fn aligned_entries() -> Vec<(String, Vec<Stroke>)> {
    crate::dictionary_fixture::generated()
        .entries
        .iter()
        .filter(|e| e.origin != crate::generate::Origin::Backup)
        .map(|e| (e.word.clone(), e.outline.clone()))
        .collect()
}

/// The [`Reader`] of [`shown`], made once.
fn shown_reader() -> &'static Reader {
    static READER: std::sync::OnceLock<Reader> = std::sync::OnceLock::new();
    READER.get_or_init(|| shown().reader())
}

/// An outline as a person reads it ([`shown`]): its known split where there is one (an outline
/// lyk wrote from its sounds, or one written its own way), else the key a backup is spelled
/// with, else as the table reads its keys ([`Notation::stroke_with`]): raw only where no spelling
/// with the aliases reads back. Every outline lyk prints for people goes through here; files
/// other programs read keep [`crate::stroke::render_outline`].
#[must_use]
pub fn outline(strokes: &[Stroke]) -> String {
    let notation = shown();
    let raw = crate::stroke::render_outline(strokes);
    if !notation.known(&raw)
        && let Some(key) = learned().lock().ok().and_then(|keys| keys.get(&raw).cloned())
    {
        return key;
    }
    notation.outline_with(shown_reader(), strokes)
}

/// An outline as each stroke's pieces, as a person reads it ([`outline`]): its known split, or
/// the key a backup is spelled with, else as the table reads its keys.
#[must_use]
pub fn outline_pieces(strokes: &[Stroke]) -> Vec<Vec<Piece>> {
    let notation = shown();
    let raw = crate::stroke::render_outline(strokes);
    if !notation.known(&raw)
        && let Some(key) = learned().lock().ok().and_then(|keys| keys.get(&raw).cloned())
    {
        let pieces: Option<Vec<Vec<Piece>>> = key
            .split('/')
            .zip(strokes)
            .map(|(part, stroke)| Notation::read_short_with(shown_reader(), part).filter(|p| p.iter().fold(0, |a, x| a | x.keys) == stroke.0))
            .collect();
        if let Some(pieces) = pieces.filter(|p| p.len() == strokes.len()) {
            return pieces;
        }
    }
    notation.outline_pieces_with(shown_reader(), strokes)
}

/// Keys spelled short that were read outside the files [`shown`] learns from (the backups, read a
/// word at a time by the lookup commands): raw outline -> its key.
fn learned() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static LEARNED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> = std::sync::OnceLock::new();
    LEARNED.get_or_init(Default::default)
}

/// Remembers a dictionary key read from a file [`shown`] does not learn from (a backup): when it
/// is spelled short, it is how its outline is shown from then on.
pub fn learn_key(key: &str) {
    let Some(strokes) = crate::stroke::parse_outline(key) else { return };
    let raw = crate::stroke::render_outline(&strokes);
    if raw != key
        && let Ok(mut keys) = learned().lock()
    {
        keys.insert(raw, key.to_owned());
    }
}

/// One stroke as a person reads it: as a one-stroke outline (see [`outline`]).
#[must_use]
pub fn stroke(stroke: Stroke) -> String {
    shown().outline_with(shown_reader(), &[stroke])
}

/// An outline held as raw text (a dictionary key, a line of a file) as a person reads it; text that
/// is no outline is returned as it is.
#[must_use]
pub fn shorten(raw: &str) -> String {
    // A key already spelled short (a dictionary key) is its own spelling
    if crate::stroke::parse_raw_outline(raw).is_none_or(|strokes| crate::stroke::render_outline(&strokes) != raw)
        && crate::stroke::parse_outline(raw).is_some()
    {
        return raw.to_owned();
    }
    crate::stroke::parse_outline(raw).map_or_else(|| raw.to_owned(), |strokes| outline(&strokes))
}

/// An outline a person typed, raw or short ([`Notation::parse_outline`] of [`shown`]).
#[must_use]
pub fn parse_outline(text: &str) -> Option<Vec<Stroke>> {
    shown().parse_outline(text)
}

/// How the outlines of one run of keys split by their sounds: each way it was written, and how
/// often.
#[derive(Debug, Clone, Default)]
pub struct Split {
    /// The hand: `true` for the left
    pub left: bool,
    /// The run's keys
    pub keys: u32,
    /// Each way, written in short form, and how many strokes split so
    pub ways: BTreeMap<String, usize>,
    /// How the base aliases alone read it
    pub table: String,
}

/// The short notation measured on the built dictionary, and what the measuring found.
#[derive(Debug, Clone, Default)]
pub struct Measured {
    pub notation: Notation,
    /// Every run of keys more than one way was split, or split another way than the base
    /// aliases read it, by hand and keys
    pub splits: Vec<Split>,
    /// Outlines whose every stroke was read back to its sounds
    pub known: usize,
    /// Of those, the ones the solver's chord tables attributed (not written syllable by syllable)
    pub aligned: usize,
    /// Of the outlines given for attribution (every deployed one), how many have a known split
    pub others_known: usize,
    /// How many were given
    pub others: usize,
    /// Each vowel chord (the vowel keys of a stroke written from its sounds) and the sounds it
    /// wrote, how often
    pub vowels: BTreeMap<u32, BTreeMap<String, usize>>,
    /// Each right-hand chord a coda piece was written with (two keys or more) and the sounds it
    /// wrote, how often
    pub chords: BTreeMap<u32, BTreeMap<String, usize>>,
    /// Outlines written from the split the generator recorded
    pub with_record: usize,
    /// Of the deployed ones, those the chord tables could not attribute: what recording unlocked
    pub unlocked: usize,
    /// The same, by what the tables miss in them ([`classes`]); an outline may count under several
    pub unlocked_by: BTreeMap<String, usize>,
    /// Backup joins whose split is their pieces' splits (`compose_backups`)
    pub composed: usize,
}

/// A stroke's left and right run in short form.
/// One stroke's runs of each hand, and its vowel part when [`SOUND_MARKS`] writes it.
type Runs = (String, String, Option<&'static str>);

/// Each piece's tokens: a sound with an alias of its own is that alias; a sound written with
/// keys that are no alias (`-FRB` for the *v* of `serve`) is its keys as they are, so no alias
/// claims a sound that is not there; a run of sounds a cluster rule writes is its sounds'
/// letters (`-FT` is S T), else read by the table. All tokens in order of their lowest key, and
/// two tokens side by side whose keys are a [`CLUSTERS`] chord are its symbol (K and S, `X`).
fn piece_text(table: &[Alias], pieces: &[(Stroke, Vec<String>)]) -> String {
    let mut all: Vec<(u32, String)> = Vec::new();
    // A key two pieces share (the `R` of `march`, in the vowel's `R` and in `-FRPB`) is
    // written once
    let mut written = 0u32;
    for (stroke, sounds) in pieces {
        let bits = stroke.0 & !Stroke::STAR & !written;
        written |= bits;
        if bits == 0 {
            continue;
        }
        if let Some((_, text)) = table.iter().find(|(keys, _)| *keys == bits) {
            all.push((bits, text.clone()));
        } else if let [sound] = sounds.as_slice()
            && let Some(text) = respelled(sound)
        {
            // A sound written with the `R` its spelling has (`CH.rch`, `-FRPB`, `RČ`)
            all.push((bits, text));
        } else if sounds.len() == 1 {
            all.extend((0..32).filter(|i| bits & (1 << i) != 0).map(|i| (1 << i, raw(1 << i))));
        } else if !sounds.is_empty()
            && let Some(text) = sounds.iter().map(|s| letters(s)).collect::<Option<String>>()
        {
            all.push((bits, text));
        } else {
            all.extend(tokens(table, bits));
        }
    }
    all.sort_by_key(|(keys, _)| keys.trailing_zeros());
    merge_clusters(&mut all);
    all.into_iter().map(|(_, text)| text).collect()
}

/// Whether a sound (`AH0`, `ER1`, `UW.oo`) is a vowel.
fn is_vowel(sound: &str) -> bool {
    let base: String = sound.split('.').next().unwrap_or(sound).chars().filter(char::is_ascii_alphabetic).collect();
    matches!(base.as_str(), "AA" | "AE" | "AH" | "AO" | "AW" | "AY" | "EH" | "ER" | "EY" | "IH" | "IY" | "OW" | "OY" | "UH" | "UW")
}

/// One stroke's runs written from the groups the generator recorded for it
/// ([`crate::rules::Group`]): each hand's share of each group, with its consonant sounds, as
/// [`piece_text`] writes pieces. A group's keys on the vowel keys are the vowel's (written by its
/// mark); a vowel and the consonant it took (`AR`) give the hand the consonant.
fn recorded_runs(aliases: &(Vec<Alias>, Vec<Alias>), groups: &[crate::rules::Group]) -> Runs {
    let hand = |mask: u32| -> Vec<(Stroke, Vec<String>)> {
        groups
            .iter()
            .filter(|(keys, _)| keys & mask != 0)
            .map(|(keys, sounds)| (Stroke(keys & mask), sounds.iter().filter(|s| !is_vowel(s)).cloned().collect()))
            .collect()
    };
    let vowel = groups.iter().find_map(|(keys, sounds)| {
        let vowels = keys & Stroke::VOWELS;
        if vowels == 0 {
            return None;
        }
        sounds.iter().filter(|s| is_vowel(s)).find_map(|s| sound_mark(vowels, s))
    });
    (piece_text(&aliases.0, &hand(Stroke::LEFT)), piece_text(&aliases.1, &hand(Stroke::RIGHT)), vowel)
}

/// What a recorded split writes that the chord tables cannot attribute, by kind, for the report:
/// a key written for a sound its letter is not (`S as Z`: the *z* of *seems* on `-S`), a chord
/// struck around another (`-GS` around `-T`), a stroke with no vowel keys.
fn classes(groups: &[crate::rules::Group], stroke: Stroke) -> Vec<String> {
    let mut out = Vec::new();
    for (i, (keys, sounds)) in groups.iter().enumerate() {
        let consonants: Vec<&String> = sounds.iter().filter(|s| !is_vowel(s)).collect();
        let hand = keys & (Stroke::LEFT | Stroke::RIGHT);
        if let [sound] = consonants.as_slice()
            && hand.is_power_of_two()
            && let Some(letter) = letters(sound)
            && raw(hand) != letter
        {
            out.push(format!("{} as {letter}", raw(hand)));
        }
        let span = |k: u32| if k == 0 { 0 } else { (1u32 << (32 - k.leading_zeros())) - (1u32 << k.trailing_zeros()) };
        if groups.iter().enumerate().any(|(j, (other, _))| j != i && hand.count_ones() > 1 && span(hand) & other & (Stroke::LEFT | Stroke::RIGHT) & !keys != 0) {
            out.push("a chord struck around another".to_owned());
        }
    }
    if stroke.0 & Stroke::VOWELS == 0 {
        out.push("no vowel keys".to_owned());
    }
    out.sort();
    out.dedup();
    out
}

/// One stroke's runs as its sounds split them: the short form of the left and the right run, or
/// `None` where the pieces do not add up to the stroke's keys.
fn sounded(rules: &Rules, aliases: &(Vec<Alias>, Vec<Alias>), syllable: &Syllable, stroke: Stroke) -> Option<Runs> {
    let onset = rules.consonant_pieces(&syllable.onset, true)?;
    let left_keys: u32 = onset.iter().fold(0, |a, (s, _)| a | s.0);
    if left_keys & !Stroke::STAR != stroke.0 & Stroke::LEFT {
        return None;
    }
    let right_of = |pieces: &[(Stroke, Vec<String>)]| pieces.iter().fold(0, |a, (s, _)| a | (s.0 & Stroke::RIGHT));
    let want = stroke.0 & Stroke::RIGHT;
    // The whole coda, or the coda after a first sound the vowel took (`AA R`)
    let coda = rules
        .consonant_pieces(&syllable.coda, false)
        .filter(|p| right_of(p) == want)
        .or_else(|| {
            syllable.coda.get(1..).and_then(|rest| rules.consonant_pieces(rest, false)).filter(|p| right_of(p) == want)
        })?;
    let right: Vec<(Stroke, Vec<String>)> =
        coda.into_iter().map(|(s, sounds)| (Stroke(s.0 & Stroke::RIGHT), sounds)).collect();
    let vowel = sound_mark(stroke.0 & Stroke::VOWELS, &syllable.vowel);
    Some((piece_text(&aliases.0, &onset), piece_text(&aliases.1, &right), vowel))
}

/// Two tokens side by side whose keys are a [`CLUSTERS`] chord, written as its symbol when they
/// are the chord's own sounds: the same letters in another order (`ŠN` and `T` are `TŠN`), or the
/// letters of the sounds it stands for (`K` and `S` are `X`).
fn merge_clusters(all: &mut Vec<(u32, String)>) {
    let clusters: Vec<(u32, &str, &str)> =
        CLUSTERS.iter().filter_map(|(keys, text, sounds)| Some((Stroke::parse(keys)?.0, *text, *sounds))).collect();
    let mut i = 0;
    while i + 1 < all.len() {
        let both = all[i].0 | all[i + 1].0;
        let mut have: Vec<char> = format!("{}{}", all[i].1, all[i + 1].1).chars().collect();
        have.sort_unstable();
        let same = |text: &str| {
            let mut want: Vec<char> = text.chars().collect();
            want.sort_unstable();
            want == have
        };
        let found = clusters.iter().find(|(keys, text, sounds)| {
            *keys == both && (same(text) || sounds.split(' ').map(letters).collect::<Option<String>>().is_some_and(|l| same(&l)))
        });
        if let Some((_, text, _)) = found {
            all[i] = (both, (*text).to_owned());
            all.remove(i + 1);
        } else {
            i += 1;
        }
    }
}

/// A word's (or a phrase's, word by word) pronunciations, each sound a `CMUdict` name.
fn sounds_of(pron: &crate::data::Pronunciations, text: &str) -> Option<Vec<Vec<String>>> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase())
        .collect();
    if words.is_empty() || words.iter().any(String::is_empty) {
        return None;
    }
    if let [word] = words.as_slice() {
        return pron.get(word).cloned();
    }
    // A phrase: each word's first pronunciation, in order
    let mut all = Vec::new();
    for word in &words {
        all.extend(pron.get(word)?.first()?.iter().cloned());
    }
    Some(vec![all])
}

/// One hand's keys written as `groups` split them: from the lowest key, the group holding it (all
/// down) as the alias for exactly those keys or their own letters, else the key's own letter.
fn split_text(aliases: &[Alias], bits: u32, groups: &[u32]) -> String {
    let mut left = bits;
    let mut all: Vec<(u32, String)> = Vec::new();
    while left != 0 {
        let low = left.isolate_lowest_one();
        let group = groups.iter().copied().find(|&g| g & low != 0 && g & !left == 0 && g & !bits == 0).unwrap_or(low);
        all.push((group, aliases.iter().find(|(keys, _)| *keys == group).map_or_else(|| raw(group), |(_, text)| text.clone())));
        left &= !group;
    }
    merge_clusters(&mut all);
    all.into_iter().map(|(_, text)| text).collect()
}

/// The solver's model and the outlines to attribute with its chord tables ([`measure`]).
pub type Attribute<'a> = (&'a crate::rules::solve::Model, &'a [(String, Vec<Stroke>)]);

/// The fewest strokes a measured compound must write before it is one.
const MIN_COMPOUND: usize = 10;

/// The short notation for these entries: the base aliases, a compound alias for each run whose
/// sounds usually split another way than they read it, and the outlines whose own sounds split
/// another way than the finished table reads them. Only strokes the rules write syllable by
/// syllable from a word's sounds count: a brief's keys say nothing about its sounds.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn measure(
    rules: &Rules,
    pron: &crate::data::Pronunciations,
    entries: &[(String, Vec<Stroke>)],
    align: Option<Attribute>,
    recorded: &HashMap<String, crate::rules::Split>,
) -> Measured {
    let aliases = base(rules);
    let middle = vowel_marks();
    let curated: Vec<u32> = CLUSTERS.iter().filter_map(|(keys, _, _)| Some(Stroke::parse(keys)?.0)).collect();
    let mut ways: HashMap<(bool, u32), BTreeMap<String, usize>> = HashMap::new();
    let mut vowels: BTreeMap<u32, BTreeMap<String, usize>> = BTreeMap::new();
    let mut chords: BTreeMap<u32, BTreeMap<String, usize>> = BTreeMap::new();
    // Each outline read back to its sounds: the outline, and each stroke's two runs
    let mut known: Vec<(&[Stroke], Vec<Runs>)> = Vec::new();
    // Every outline the generator recorded a split for is written from it
    let mut with_record = 0;
    for (_, outline) in entries {
        let Some(split) = recorded.get(&crate::stroke::render_outline(outline)) else { continue };
        if split.len() != outline.len() {
            continue;
        }
        let runs: Vec<Runs> = split.iter().map(|groups| recorded_runs(&aliases, groups)).collect();
        for (stroke, (left, right, _)) in outline.iter().zip(&runs) {
            for (is_left, keys, text) in [(true, stroke.0 & Stroke::LEFT, left), (false, stroke.0 & Stroke::RIGHT, right)] {
                if keys.count_ones() >= 2 {
                    *ways.entry((is_left, keys)).or_default().entry(text.clone()).or_default() += 1;
                }
            }
        }
        with_record += 1;
        known.push((outline, runs));
    }
    let has_record: std::collections::HashSet<&[Stroke]> = known.iter().map(|(o, _)| *o).collect();
    for (word, outline) in entries {
        if outline.iter().any(|s| s.0 & Stroke::SPELL != 0) {
            continue;
        }
        let Some(variants) = pron.get(word) else { continue };
        let read = variants.iter().find_map(|sounds| {
            let syllables = rules.syllables(&rules.label(word, sounds))?;
            if syllables.len() != outline.len() {
                return None;
            }
            syllables
                .iter()
                .zip(outline)
                .map(|(syllable, &stroke)| {
                    let keys = Stroke(stroke.0 & !Stroke::JOIN);
                    (rules.syllable_stroke(syllable)? == keys).then_some(())?;
                    sounded(rules, &aliases, syllable, keys)
                })
                .collect::<Option<Vec<_>>>()
        });
        let Some(runs) = read else { continue };
        let recorded_too = has_record.contains(outline.as_slice());
        // What the vowel chords and the right hand's chords wrote (the first pronunciation that
        // reads the outline back)
        if let Some(syllables) = variants.iter().find_map(|sounds| rules.syllables(&rules.label(word, sounds)).filter(|s| s.len() == outline.len())) {
            for (syllable, stroke) in syllables.iter().zip(outline.iter()) {
                let v = stroke.0 & Stroke::VOWELS;
                if v.count_ones() >= 2 {
                    let sound: String = syllable.vowel.split('.').next().unwrap_or_default().chars().filter(char::is_ascii_alphabetic).collect();
                    *vowels.entry(v).or_default().entry(sound).or_default() += 1;
                }
                for (keys, sounds) in rules.consonant_pieces(&syllable.coda, false).into_iter().flatten() {
                    let keys = keys.0 & Stroke::RIGHT;
                    if keys.count_ones() >= 2 {
                        let sounds: Vec<&str> = sounds.iter().map(|s| s.split('.').next().unwrap_or_default()).collect();
                        *chords.entry(keys).or_default().entry(sounds.join(" ")).or_default() += 1;
                    }
                }
            }
        }
        if recorded_too {
            continue;
        }
        for (stroke, (left, right, _)) in outline.iter().zip(&runs) {
            for (is_left, keys, text) in [(true, stroke.0 & Stroke::LEFT, left), (false, stroke.0 & Stroke::RIGHT, right)] {
                if keys.count_ones() >= 2 {
                    *ways.entry((is_left, keys)).or_default().entry(text.clone()).or_default() += 1;
                }
            }
        }
        known.push((outline, runs));
    }
    // Every other outline (short forms, folded strokes, briefs, phrases, extras...) whose keys the
    // solver's chord tables attribute to its word's sounds one way only
    let mut aligned = 0;
    let (mut unlocked, mut unlocked_by) = (0, BTreeMap::<String, usize>::new());
    let (mut others_known, mut others_total) = (0, 0);
    if let Some((model, others)) = align {
        let seen: std::collections::HashSet<&[Stroke]> = known.iter().map(|(o, _)| *o).filter(|o| !has_record.contains(o)).collect();
        let read = |(word, outline): &(String, Vec<Stroke>)| -> Option<Vec<Runs>> {
                if seen.contains(outline.as_slice()) || outline.iter().any(|s| s.0 & (Stroke::SPELL | NUMBER) != 0) {
                    return None;
                }
                let run: Vec<u32> = outline.iter().map(|s| s.0).collect();
                sounds_of(pron, word)?.iter().find_map(|sounds| model.split_for(&run, sounds).map(|split| (split, sounds))).map(|(split, sounds)| {
                    // One stroke for a word of one vowel: that vowel is the stroke's
                    let mut vowels = sounds.iter().filter(|s| is_vowel(s));
                    let only = vowels.next().filter(|_| vowels.next().is_none() && outline.len() == 1);
                    outline
                        .iter()
                        .zip(&split)
                        .map(|(s, groups)| {
                            let vowel = only.and_then(|sound| sound_mark(s.0 & Stroke::VOWELS, sound));
                            (split_text(&aliases.0, s.0 & Stroke::LEFT, groups), split_text(&aliases.1, s.0 & Stroke::RIGHT, groups), vowel)
                        })
                        .collect()
                })
        };
        // Four threads, each a share of the outlines, in order
        let share = others.len().div_ceil(4).max(1);
        let found: Vec<Option<Vec<Runs>>> = std::thread::scope(|scope| {
            // Every thread is started before any is joined
            #[allow(clippy::needless_collect)]
            let handles: Vec<_> = others.chunks(share).map(|chunk| scope.spawn(move || chunk.iter().map(read).collect::<Vec<_>>())).collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        others_known = others.iter().filter(|(_, o)| seen.contains(o.as_slice()) || has_record.contains(o.as_slice())).count();
        others_total = others.len();
        for ((_, outline), runs) in others.iter().zip(found) {
            if has_record.contains(outline.as_slice()) {
                // Known by its record: what the record unlocked, where the tables found nothing
                if runs.is_none() {
                    unlocked += 1;
                    if let Some(split) = recorded.get(&crate::stroke::render_outline(outline)) {
                        let mut kinds: Vec<String> = split.iter().zip(outline.iter()).flat_map(|(g, s)| classes(g, *s)).collect();
                        kinds.sort();
                        kinds.dedup();
                        if kinds.is_empty() {
                            kinds.push("other (the tables' attribution was ambiguous or missed)".to_owned());
                        }
                        for kind in kinds {
                            *unlocked_by.entry(kind).or_default() += 1;
                        }
                    }
                }
                continue;
            }
            let Some(runs) = runs else { continue };
            aligned += 1;
            others_known += 1;
            for (stroke, (left, right, _)) in outline.iter().zip(&runs) {
                for (is_left, keys, text) in [(true, stroke.0 & Stroke::LEFT, left), (false, stroke.0 & Stroke::RIGHT, right)] {
                    if keys.count_ones() >= 2 {
                        *ways.entry((is_left, keys)).or_default().entry(text.clone()).or_default() += 1;
                    }
                }
            }
            known.push((outline, runs));
        }
    }
    // A compound where the commonest way is not how the base aliases read the run
    let (mut left, mut right) = aliases.clone();
    // The compounds measured here (hand, keys, strokes that split so), beyond the base aliases
    let mut added: Vec<(bool, u32, usize)> = Vec::new();
    let mut splits = Vec::new();
    let mut keys: Vec<&(bool, u32)> = ways.keys().collect();
    keys.sort();
    for key in keys {
        let (is_left, bits) = *key;
        let counted = &ways[key];
        let table = cluster(if is_left { &aliases.0 } else { &aliases.1 }, bits);
        let Some((best, _)) = counted.iter().max_by_key(|(text, n)| (**n, std::cmp::Reverse((*text).clone()))) else { continue };
        if counted.len() > 1 || *best != table {
            splits.push(Split { left: is_left, keys: bits, ways: counted.clone(), table: table.clone() });
        }
        // Not over a cluster symbol, and never a spelling another chord of the hand already has:
        // it would read back as that chord (those outlines are written their own way instead)
        // Nor one that is only the keys' own letters (it would only keep the table from reading
        // them), nor one a handful of strokes use: those outlines are written their own way
        let hand = if is_left { &mut left } else { &mut right };
        let used = counted.get(best).copied().unwrap_or(0);
        // Its keys' own letters in another order say only the order of the sounds, not a group
        let sorted = |t: &str| {
            let mut c: Vec<char> = t.chars().collect();
            c.sort_unstable();
            c
        };
        if *best != table
            && !curated.contains(&bits)
            && !hand.iter().any(|(_, t)| t == best)
            && sorted(best) != sorted(&raw(bits))
            && used >= MIN_COMPOUND
        {
            hand.push((bits, best.clone()));
            added.push((is_left, bits, used));
        }
    }
    // Every run of a hand's keys must read back as itself once written: a compound that makes some
    // run read as other keys goes, the least used first, until none does
    drop_unreadable(&mut left, Stroke::LEFT, &mut added, true);
    drop_unreadable(&mut right, Stroke::RIGHT, &mut added, false);
    let mut notation = Notation { left, right, middle, ..Notation::default() };
    // The outlines the finished table reads another way than their sounds split, and those it
    // reads as they split: both are known splits
    let mut agree = BTreeSet::new();
    let reader = notation.reader();
    for (outline, runs) in &known {
        let own: Vec<String> = outline.iter().zip(runs).map(|(&s, runs)| assemble(s, runs, &notation.middle)).collect();
        let own = own.join("/");
        let raw = crate::stroke::render_outline(outline);
        // Known with no group at all: written raw, listed where the table would group its keys
        // (`orb` is O R B, not the `OŠ` the table reads)
        if own == raw {
            if notation.table_outline(outline) != raw {
                notation.outlines.insert(raw, own);
            }
            continue;
        }
        if own == notation.table_outline(outline) {
            agree.insert(raw);
        } else if own.split('/').map(|part| notation.parse_stroke_with(&reader, part)).collect::<Option<Vec<_>>>().as_deref() == Some(*outline) {
            notation.outlines.insert(raw, own);
        }
        // Else its own split does not read back as its keys (two sounds on one key, `K` and the
        // `Y` of `KWR`): not known, written raw
    }
    let composed = compose_backups(&mut notation, &mut agree, &known, entries);
    notation.agree = agree;
    Measured { notation, splits, known: known.len(), vowels, chords, aligned, others_known, others: others_total, with_record, unlocked, unlocked_by, composed }
}

/// Drops measured compounds from one hand's `aliases` until every run of the hand's keys, written
/// with them, reads back as itself: of the compounds in a run that does not, the one fewest strokes
/// split so goes first. `added` lists the measured compounds (hand, keys, strokes).
fn drop_unreadable(aliases: &mut Vec<Alias>, mask: u32, added: &mut Vec<(bool, u32, usize)>, is_left: bool) {
    let keys: Vec<u32> = (0..32).filter(|i| mask & (1 << i) != 0).map(|i| 1u32 << i).collect();
    loop {
        let tokens = hand_tokens(aliases, mask);
        let mut culprits: Vec<u32> = Vec::new();
        for combo in 1u32..(1 << keys.len()) {
            let bits = keys.iter().enumerate().filter(|(i, _)| combo & (1 << i) != 0).fold(0, |a, (_, k)| a | k);
            let text = cluster(aliases, bits);
            let mut pieces = Vec::new();
            let back = read_hand(&text, &tokens, &mut pieces).map(|()| pieces.iter().fold(0, |a, p| a | p.keys));
            if back != Some(bits) {
                // Every measured compound that could be in the way: within the run, or read from it
                culprits.extend(added.iter().filter(|(l, k, _)| *l == is_left && (k & !bits == 0 || pieces.iter().any(|p| p.keys == *k))).map(|(_, k, _)| *k));
            }
        }
        let Some(worst) = added
            .iter()
            .filter(|(l, k, _)| *l == is_left && culprits.contains(k))
            .min_by_key(|(_, k, used)| (*used, *k))
            .map(|(_, k, _)| *k)
        else {
            return;
        };
        aliases.retain(|(k, _)| *k != worst);
        added.retain(|(l, k, _)| !(*l == is_left && *k == worst));
    }
}

/// The outlines left unknown (the backup joins) composed from known pieces: an outline whose
/// strokes run through other known outlines back to back (a stem and a suffix chord, two words,
/// an earlier join) splits as its pieces do, each stroke written as in its piece. Each one found is
/// listed as the others are, and is a piece for the joins after it. Returns how many.
fn compose_backups(notation: &mut Notation, agree: &mut BTreeSet<String>, known: &[(&[Stroke], Vec<Runs>)], entries: &[(String, Vec<Stroke>)]) -> usize {
    let key = |strokes: &[Stroke]| -> Vec<u32> { strokes.iter().map(|s| s.0 & !Stroke::JOIN).collect() };
    // Each known outline's strokes, written without the join key
    let mut pieces: HashMap<Vec<u32>, Vec<String>> = HashMap::new();
    let middle = notation.middle.clone();
    let reader = notation.reader();
    for (outline, runs) in known {
        let texts = outline.iter().zip(runs).map(|(&s, runs)| assemble(Stroke(s.0 & !Stroke::JOIN), runs, &middle)).collect();
        pieces.entry(key(outline)).or_insert(texts);
    }
    // The star marker after a word names no sound
    pieces.entry(vec![Stroke::STAR]).or_insert_with(|| vec!["*".to_owned()]);
    let mut count = 0;
    for (_, outline) in entries {
        if outline.len() < 2 || outline.iter().any(|s| s.0 & (Stroke::SPELL | NUMBER) != 0) {
            continue;
        }
        let bits = key(outline);
        if pieces.contains_key(&bits) {
            continue;
        }
        // best[i]: the strokes before `i` written, through pieces back to back
        let n = bits.len();
        let mut best: Vec<Option<Vec<String>>> = vec![None; n + 1];
        best[0] = Some(Vec::new());
        for i in 0..n {
            let Some(before) = best[i].clone() else { continue };
            for j in (i + 1..=n).rev() {
                if best[j].is_none()
                    && let Some(texts) = pieces.get(&bits[i..j])
                {
                    let mut all = before.clone();
                    all.extend(texts.iter().cloned());
                    best[j] = Some(all);
                }
            }
        }
        let Some(texts) = best[n].take() else { continue };
        let own: Vec<String> =
            texts.iter().zip(outline).map(|(text, s)| if s.0 & Stroke::JOIN != 0 { format!("+{text}") } else { text.clone() }).collect();
        let own = own.join("/");
        let raw = crate::stroke::render_outline(outline);
        count += 1;
        pieces.insert(bits, texts);
        if own == raw {
            if notation.table_outline(outline) != raw {
                notation.outlines.insert(raw, own);
            }
            continue;
        }
        if own == notation.table_outline(outline) {
            agree.insert(raw);
        } else if own.split('/').map(|part| notation.parse_stroke_with(&reader, part)).collect::<Option<Vec<_>>>().as_deref() == Some(outline.as_slice()) {
            notation.outlines.insert(raw, own);
        }
    }
    count
}

/// What [`measure`] found, as `build --report` prints it: each run split more than one way, how
/// often each way, and the way the table now reads it.
#[must_use]
pub fn report(measured: &Measured) -> String {
    let mut out = format!(
        "short notation: {} outlines read back to their sounds ({} of them attributed by the solver's chord tables, not syllable by syllable), {} written their own way; {} of {} deployed outlines have a known split\n",
        measured.known,
        measured.aligned,
        measured.notation.outlines.len(),
        measured.others_known,
        measured.others
    );
    let _ = writeln!(
        out,
        "  {} outlines written from the split the generator recorded; {} deployed ones the chord tables alone could not attribute; {} backup joins composed from known pieces",
        measured.with_record, measured.unlocked, measured.composed
    );
    let mut by: Vec<(&String, &usize)> = measured.unlocked_by.iter().collect();
    by.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (kind, n) in by {
        let _ = writeln!(out, "    unlocked, {kind}: {n}");
    }
    for split in &measured.splits {
        let keys = if split.left { raw(split.keys) } else { format!("-{}", raw(split.keys)) };
        let total: usize = split.ways.values().sum();
        let mut ways: Vec<(&String, &usize)> = split.ways.iter().collect();
        ways.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let shown: Vec<String> = ways.iter().map(|(text, n)| format!("{text} {n}")).collect();
        let _ = writeln!(out, "  {keys:<8} {total:>6} strokes: {}  (base reads {})", shown.join(", "), split.table);
    }
    let tally = |counts: &BTreeMap<String, usize>| {
        let mut all: Vec<(&String, &usize)> = counts.iter().collect();
        all.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        all.iter().take(6).map(|(sound, n)| format!("{sound} {n}")).collect::<Vec<_>>().join(", ")
    };
    let _ = writeln!(out, "vowel chords and the sounds they write (strokes written from a word's sounds):");
    for (keys, counts) in &measured.vowels {
        let mark = measured.notation.middle.iter().find(|(k, _)| k == keys).map_or("", |(_, m)| m.as_str());
        let _ = writeln!(out, "  {:<5} {mark:<2} {:>6}: {}", raw(*keys), counts.values().sum::<usize>(), tally(counts));
    }
    let _ = writeln!(out, "right-hand chords and the sounds they write:");
    for (keys, counts) in &measured.chords {
        let text = cluster(&measured.notation.right, *keys);
        let _ = writeln!(out, "  -{:<7} {text:<4} {:>6}: {}", raw(*keys), counts.values().sum::<usize>(), tally(counts));
    }
    let _ = writeln!(
        out,
        "known splits: {} outlines agree with the table, {} written their own way",
        measured.notation.agree.len(),
        measured.notation.outlines.len()
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> Stroke {
        Stroke::parse(text).expect("a stroke")
    }

    fn table() -> Notation {
        let rules = &crate::dictionary_fixture::setup().rules;
        let (left, right) = base(rules);
        Notation { left, right, middle: vowel_marks(), ..Notation::default() }
    }

    #[test]
    fn the_base_aliases_are_the_sound_tables_chords() {
        let t = table();
        let find = |aliases: &[Alias], keys: &str| aliases.iter().find(|(b, _)| raw(*b) == keys).map(|(_, t)| t.clone());
        assert_eq!(find(&t.left, "TPH").as_deref(), Some("N"));
        assert_eq!(find(&t.left, "SKWR").as_deref(), Some("J"));
        assert_eq!(find(&t.left, "HR").as_deref(), Some("L"));
        assert_eq!(find(&t.right, "PB").as_deref(), Some("N"));
        assert_eq!(find(&t.right, "PBLG").as_deref(), Some("J"));
        assert_eq!(find(&t.left, "TH").as_deref(), Some("Þ"));
        assert_eq!(find(&t.left, "KH").as_deref(), Some("Č"));
        assert_eq!(find(&t.right, "RB").as_deref(), Some("Š"));
        assert_eq!(find(&t.right, "FP").as_deref(), Some("Č"));
        assert_eq!(find(&t.right, "PBG").as_deref(), Some("Ŋ"));
        assert_eq!(find(&t.right, "GS").as_deref(), Some("ŠN"));
        assert_eq!(find(&t.right, "BGS").as_deref(), Some("X"));
        assert_eq!(find(&t.left, "KP").as_deref(), Some("X"));
        assert_eq!(find(&t.right, "FRB").as_deref(), Some("RV"));
        assert_eq!(find(&t.right, "GTS").as_deref(), Some("TŠN"));
        assert_eq!(find(&t.left, "SR").as_deref(), Some("V"));
        assert_eq!(find(&t.left, "S"), None, "a key written as its own letter needs none");
    }

    #[test]
    fn strokes_are_written_short() {
        let t = table();
        assert_eq!(t.stroke(s("TPHAEPL")), "NAEM");
        assert_eq!(t.stroke(s("-PB")), "-N");
        assert_eq!(t.stroke(s("KAT")), "KAT");
        assert_eq!(t.stroke(s("+STKPWAEUGS")), "+ZĀŠN");
        assert_eq!(t.stroke(s("#TR-RL")), "#TR-RL");
        assert_eq!(t.stroke(s("SKWR-PBLG")), "J-J");
        assert_eq!(t.stroke(s("TPHROUR")), "NROUR", "without the measured compound");
        // The vowel marks, the star after the mark, and the keys as they are without one
        assert_eq!(t.stroke(s("TPHAOEUT")), "NĪT");
        assert_eq!(t.stroke(s("TKAEU")), "DĀ");
        assert_eq!(t.stroke(s("HROE")), "LŌ");
        assert_eq!(t.stroke(s("TPHAO*EUT")), "NĪ*T");
        assert_eq!(t.stroke(s("TPHA*T")), "NA*T");
        assert_eq!(t.stroke(s("TPH*EUT")), "NI*T");
        // The right hand's symbols, and a T struck inside the shun chord
        assert_eq!(t.stroke(s("TPHAEUGTS")), "NĀTŠN");
        assert_eq!(t.stroke(s("TPHAEUGS")), "NĀŠN");
        assert_eq!(t.stroke(s("AEBGS")), "AEX");
        assert_eq!(t.stroke(s("PWAUL")), "BÔL");
        assert_eq!(t.stroke(s("PWAOBG")), "BÜK", "the table writes AO as Ü");
        assert_eq!(t.stroke(s("PWOEUL")), "BOIL");
        assert_eq!(t.stroke(s("HOUS")), "HOUS");
        assert_eq!(t.stroke(s("WEURB")), "WIŠ");
        assert_eq!(t.stroke(s("PHUFP")), "MUČ");
        assert_eq!(t.stroke(s("TABGS")), "TAX");
        assert_eq!(t.stroke(s("KPEBGT")), "XEKT");
        // A one-letter alias wraps around one-letter aliases where that takes fewer letters, the
        // letters in the order of their lowest key: `SR` V around `KP` X, never around a lone key
        assert_eq!(t.stroke(s("SKPRAELG")), "VXAELG");
        assert_eq!(t.stroke(s("STPRAOEUT")), "VFĪT");
        assert_eq!(t.stroke(s("SPWRAEUT")), "VBĀT");
        assert_eq!(t.stroke(s("STRAEUT")), "STRĀT", "T alone: SR is not read around it");
        assert_eq!(t.stroke(s("SKWRAEUT")), "JĀT");
        for text in ["VXAELG", "SXRAELG", "XVAELG", "SKPRAELG"] {
            assert_eq!(t.parse_stroke(text), Some(s("SKPRAELG")), "{text}");
        }
        let pieces: Vec<(String, u32)> = t.pieces(s("SKPRAELG")).into_iter().map(|p| (p.text, p.keys)).collect();
        assert_eq!(pieces[0], ("V".to_owned(), s("SR").0), "V groups S and R, keys apart");
        assert_eq!(pieces[1], ("X".to_owned(), s("KP").0));
        for (raw, short) in [("TPHAOEUT", "NĪT"), ("TPHAO*EUT", "NĪ*T"), ("TPHAEUGTS", "NĀTŠN"), ("WEURB", "WIŠ"), ("PWOEUL", "BOIL"), ("PWAOBG", "BÜK")] {
            assert_eq!(t.parse_stroke(short), Some(s(raw)), "{short}");
            assert_eq!(t.parse_stroke(raw), Some(s(raw)), "{raw}");
        }
        // ASCII input where it reads no other keys, and the star on either side of a mark
        assert_eq!(t.parse_stroke("NIT"), Some(s("TPHEUT")), "I is EU, the short i");
        assert_eq!(t.stroke(s("SEUT")), "SIT");
        assert_eq!(t.parse_stroke("SEUT"), Some(s("SEUT")));
        assert_eq!(t.parse_stroke("WISH"), Some(s("WEURB")));
        assert_eq!(t.parse_stroke("WEUSH"), Some(s("WEURB")));
        assert_eq!(t.parse_stroke("MUCH"), Some(s("PHUFP")));
        assert_eq!(t.parse_stroke("CHEUP"), Some(s("KHEUP")));
        assert_eq!(t.parse_stroke("SING"), Some(s("SEUPBG")));
        assert_eq!(t.parse_stroke("N*ĪT"), Some(s("TPHAO*EUT")));
        assert_eq!(t.parse_stroke("NĪAT"), None, "a key twice");
        assert_eq!(t.parse_stroke("BƱK"), Some(s("PWAOBG")), "Ʊ is AO too");
        assert_eq!(t.parse_stroke("BOI*L"), Some(s("PWO*EUL")));
    }

    #[test]
    fn ao_is_written_for_the_sound_it_stands_for() {
        let ao = Stroke::parse("AO").unwrap().0;
        assert_eq!(sound_mark(ao, "UH1"), Some("Ʊ"), "book");
        assert_eq!(sound_mark(ao, "UW.oo1"), None, "food: the table's Ü");
        assert_eq!(sound_mark(ao, "OW.oa1"), Some("AO"), "float: its keys");
        assert_eq!(sound_mark(Stroke::parse("AOU").unwrap().0, "UH1"), None, "only AO");
        let runs = ("B".to_owned(), "K".to_owned(), Some("Ʊ"));
        assert_eq!(assemble(Stroke::parse("PWAO*BG").unwrap(), &runs, &vowel_marks()), "BƱ*K");
    }

    /// The splits the generator recorded are written short: a key whose letter is not its sound's
    /// stays its key (`-S` for the *z* of *seems*: `SĒMS`), a chord struck around another is
    /// written in its cluster's symbol (`-GS` around `-T`: `NĀTŠN`), and a brief stays raw
    /// unless the rules wrote its keys.
    #[test]
    fn recorded_splits_are_written_short() {
        let short_of = |raw: &str| outline(&crate::stroke::parse_raw_outline(raw).unwrap());
        for (raw, short) in [
            ("SAOEPLS", "SĒMS"),
            ("SAOEPLZ", "SĒMZ"),
            ("TPHAEUGTS", "NĀTŠN"),
            ("TPHRA*EUTS", "NRĀ*TS"),
            ("TPHAOEUT", "NĪT"),
            ("TPHROUR", "FLOUR"),
            ("TPHAEUFP", "NĀČ"),
            ("UFP", "UČ"),
        ] {
            assert_eq!(short_of(raw), short, "{raw}");
        }
        // `public` `PUBLG`: its split is known (P, U, B, L, the K of `-G`), and its spelling reads
        // back as its keys
        let public = crate::stroke::parse_raw_outline("PUBLG").unwrap();
        assert!(shown().known("PUBLG"), "public's split is known");
        assert_eq!(shown().parse_outline(&outline(&public)), Some(public));
        // `enemy` `TPHAEPL` is a brief whose `AE` writes no vowel the rules know: its split is not
        // known, so it is written as the table reads its keys
        assert_eq!(short_of("TPHAEPL"), "NAEM");
    }

    /// The recorded split of a brief the rules wrote by a step that keeps its sounds: Plover's
    /// `SAOEPLS` is the rules' `SAOEPLZ` respelled, so its `-S` writes the *z*.
    #[test]
    fn a_respelled_brief_carries_the_rules_split() {
        let splits = &crate::dictionary_fixture::generated().splits;
        let seems = splits.get("SAOEPLS").expect("seems has a recorded split");
        let s_key = Stroke::parse("-S").unwrap().0;
        assert!(seems[0].iter().any(|(keys, sounds)| *keys == s_key && sounds.iter().any(|x| x.starts_with('Z'))), "{seems:?}");
    }

    /// A dictionary key spelled short reads back as its outline, as every reader of `out/lyk`
    /// reads it, and is how that outline is shown; a key that is raw stays raw.
    #[test]
    fn keys_spelled_short_are_read_and_learned() {
        let mut n = shown().clone();
        n.outlines.clear();
        n.agree.clear();
        n.learn_keys(r#"{"NĪT": "night", "TPHO": "no", "NĪT/+-G": "nighting"}"#);
        let night = crate::stroke::parse_raw_outline("TPHAOEUT").unwrap();
        assert!(n.known("TPHAOEUT"));
        assert_eq!(n.outline(&night), "NĪT");
        assert!(!n.known("TPHO"));
        assert_eq!(n.key_with(&n.reader(), &night), "NĪT");
        assert_eq!(n.key_with(&n.reader(), &crate::stroke::parse_raw_outline("TPHO").unwrap()), "NO", "unknown: the table's reading");
        // The global reader takes both forms once the table is made
        assert_eq!(crate::stroke::parse_outline("NĪT/+-G"), crate::stroke::parse_raw_outline("TPHAOEUT/+-G"));
        assert_eq!(crate::stroke::parse_outline("TPHAOEUT"), Some(night));
    }

    #[test]
    fn the_measured_table_reads_flower_as_its_sounds() {
        let setup = crate::dictionary_fixture::setup();
        let generated = crate::dictionary_fixture::generated();
        let entries: Vec<(String, Vec<Stroke>)> =
            generated.entries.iter().map(|e| (e.word.clone(), e.outline.clone())).collect();
        let measured = measure(&setup.rules, &setup.pron, &entries, None, &HashMap::new());
        let n = &measured.notation;
        assert_eq!(cluster(&n.left, s("TPHR").0), "FL", "{}", report(&measured));
        assert_eq!(n.stroke(s("TPHROUR")), "FLOUR");
        assert_eq!(n.stroke(s("TPHAEPL")), "NAEM");
        assert!(measured.known > 1000, "{}", measured.known);
        // `orb` is O, R and B, not the SH of `-RB`: known with no group, so written raw, and listed
        // (as itself) since the table would group its keys
        assert_eq!(n.outlines.get("ORB").map(String::as_str), Some("ORB"));
        assert_eq!(n.outline(&[s("ORB")]), "ORB");
        assert_eq!(n.stroke(s("ORB")), "OŠ", "the table alone");
        // No alias is only its keys' own letters, and `tax` reads as the table writes it
        assert!(n.left.iter().chain(&n.right).all(|(b, t)| raw(*b) != *t), "{:?} {:?}", n.left, n.right);
        assert_eq!(n.stroke(s("TABGS")), "TAX");
        assert!(!n.outlines.contains_key("TABGS"));
        // Each stroke has one vowel sound, so no vowel chord is ever two sounds: no outline is an
        // exception for its vowel keys alone
        assert!(measured.vowels.values().flat_map(BTreeMap::keys).all(|sound| !sound.contains(' ')));
        let json: serde_json::Value = serde_json::from_str(&n.to_json()).expect("json");
        assert_eq!(json["number"], "letters");
        assert_eq!(json["middle"]["AOEU"], "Ī");
        assert_eq!(json["middle"]["EU"], "I");
        assert_eq!(json["left"]["TPHR"], "FL");
    }

    #[test]
    fn the_shown_notation_writes_and_reads_both_forms() {
        let n = shown();
        let outline = |text: &str| crate::stroke::parse_outline(text).expect("raw");
        // An outline lyk wrote from its sounds is known: short. FL is a measured compound
        assert!(n.known("TPHRAOEUT"));
        assert_eq!(outline_of(n, "TPHRAOEUT"), "FLĪT");
        // Folded, short and brief outlines whose keys the chord tables attribute to their word's
        // sounds one way only are known too: each as its own sounds split it
        for (raw, short) in [
            ("TPHROUR", "FLOUR"),      // flower, two syllables folded on one stroke
            ("TPHRA*EUTS", "NRĀ*TS"),  // narrates: TPHR is N and R here, never FL
            ("TPHAEUFP", "NĀČ"),       // nature
            ("UFP", "UČ"),             // much
            ("-PBG", "-Ŋ"),            // think
            ("SKWRU", "JU"),           // judge
            ("TPHAOEUT", "NĪT"),       // night
        ] {
            assert!(n.known(raw), "{raw}");
            assert_eq!(outline_of(n, raw), short, "{raw}");
        }
        // The generator recorded `notation`'s split: its T struck inside the -GS of the *shun*
        // after it is written with it (`TŠN`); `nature`'s TPHRAEUFP, a brief with an R no sound
        // before the vowel has, is written as the table reads it
        assert_eq!(outline_of(n, "TPHAEUGTS"), "NĀTŠN");
        assert_eq!(outline_of(n, "TPHRAEUFP"), n.table_outline(&outline("TPHRAEUFP")));
        assert_ne!(outline_of(n, "TPHRAEUFP"), "TPHRAEUFP");
        // A brief's split is not known: written as the table reads its keys all the same
        assert!(!n.known("TPHAEPL"));
        assert_eq!(outline_of(n, "TPHAEPL"), "NAEM");
        assert_eq!(n.table_outline(&outline("TPHAEPL")), "NAEM");
        assert_eq!(outline_of(n, "-S"), "-S", "`yes`, a brief: no alias names a single key");
        // A stroke no entry has, and a join's stroke: the table's reading
        assert_eq!(outline_of(n, "TPHAOEUTS/TKPWAOEUT"), "NĪTS/GĪT");
        assert_eq!(outline_of(n, "+TKU"), "+DU");
        assert_eq!(outline_of(n, "TKPWR-P"), "GR-P");
        assert_eq!(outline_of(n, "TP-BT"), "F-BT");
        // An outline written its own way: `orb` is O R B, not the SH the table reads `-RB` as
        assert_eq!(outline_of(n, "ORB"), "ORB");
        assert_eq!(n.stroke(s("ORB")), "OŠ");
        // A number-key stroke by the table: `#` and letters
        assert_eq!(n.stroke(s("#TPH-PB")), "#N-N");
        // A join: `/+` stays as it is, each stroke by the table
        assert_eq!(n.table_outline(&outline("EPB/+PHEU")), "EN/+MI");
        for (raw, short) in [("TPHAEPL", "NAEM"), ("TPHROUR", "FLOUR"), ("ORB", "ORB"), ("#TPH-PB", "#N-N"), ("EPB/+PHEU", "EN/+MI")] {
            assert_eq!(n.parse_outline(raw), Some(outline(raw)), "{raw}");
            assert_eq!(n.parse_outline(short), Some(outline(raw)), "{short}");
        }
        // The table's own reading of `orb` reads back too, and spaces around a slash are ignored
        assert_eq!(n.parse_outline("OSH"), Some(outline("ORB")), "ASCII for Š");
        assert_eq!(n.parse_outline("OŠ"), Some(outline("ORB")));
        assert_eq!(n.parse_outline("EN / +MI"), Some(outline("EPB/+PHEU")));
        // `PL` is not how the raw notation writes `P-L`, so it is short: P and L (`HR`)
        assert_eq!(n.parse_stroke("PL"), Some(s("PHR")));
        assert_eq!(n.parse_stroke("P-L"), Some(s("P-L")));
        assert_eq!(n.parse_stroke("NAEQ"), None);
        // The vowel key is written `ə` after `+`, `~` and `#`, and typed `ə` or `'`, anywhere
        assert_eq!(n.stroke(s("əTPHAEPL")), "əNAEM");
        assert_eq!(n.stroke(s("#əTPH-PB")), "#əN-N");
        for typed in ["əNAEM", "'NAEM", "əTPHAEPL", "'TPHAEPL", "NəAEM"] {
            assert_eq!(n.parse_stroke(typed), Some(s("əTPHAEPL")), "{typed}");
        }
        assert_eq!(n.parse_stroke("ə"), Some(s("ə")));
        assert_eq!(n.parse_stroke("'"), None);
        // Most outlines lyk wrote from sounds are known
        assert!(n.agree.len() > 10_000, "{}", n.agree.len());
    }

    fn outline_of(n: &Notation, raw: &str) -> String {
        n.outline(&crate::stroke::parse_outline(raw).expect("raw"))
    }

    #[test]
    fn every_stroke_written_reads_back_as_itself() {
        let n = shown();
        let reader = n.reader();
        let mut state = 0x2545_f491_u32;
        for _ in 0..20_000 {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let bits = state & ((1 << 26) - 1);
            // The join key and the spelling marker never share a stroke
            if bits & !Stroke::MARKERS == 0 || bits & Stroke::JOIN != 0 && bits & Stroke::SPELL != 0 {
                continue;
            }
            let text = n.stroke(Stroke(bits));
            assert_eq!(n.parse_stroke(&text), Some(Stroke(bits)), "{text}");
            let written = n.stroke_with(&reader, Stroke(bits));
            assert_eq!(n.parse_stroke_with(&reader, &written), Some(Stroke(bits)), "{written}");
            let pieces: String = n.pieces(Stroke(bits)).into_iter().map(|p| p.text).collect();
            assert_eq!(pieces, text);
        }
        // Every outline written its own way reads back, and its pieces spell it
        for (raw, short) in &n.outlines {
            let strokes = crate::stroke::parse_outline(raw).expect("raw");
            assert_eq!(n.parse_outline(short).as_ref(), Some(&strokes), "{raw} {short}");
            let pieces = n.outline_pieces_with(&reader, &strokes);
            let text = pieces.iter().map(|p| p.iter().map(|p| p.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("/");
            assert_eq!(&text, short);
        }
    }

    /// Where the table's reading of a stroke reads back as other keys (its tokens side by side
    /// spell a longer alias), another grouping by the aliases that reads back is written; raw only
    /// where none does.
    #[test]
    fn a_stroke_the_table_misreads_is_spelled_another_way() {
        let r = |keys: &str| s(keys).0;
        let mut n = Notation { right: vec![(r("-BG"), "K".to_owned()), (r("-FPL"), "KS".to_owned())], ..Notation::default() };
        let reader = n.reader();
        assert_eq!(n.stroke(s("-BGS")), "-KS", "the table's reading");
        assert_eq!(n.parse_stroke_with(&reader, "-KS"), Some(s("-FPL")), "reads as other keys");
        assert_eq!(n.stroke_with(&reader, s("-BGS")), "-BGS", "no other spelling reads back: raw");
        n.right.push((r("-GS"), "Q".to_owned()));
        let reader = n.reader();
        assert_eq!(n.stroke_with(&reader, s("-BGS")), "-BQ");
        assert_eq!(n.key_with(&reader, &[s("-BGS"), s("-BG")]), "-BQ/-K");
        let pieces = n.outline_pieces_with(&reader, &[s("-BGS")]);
        assert_eq!(pieces[0].iter().map(|p| p.text.as_str()).collect::<String>(), "-BQ");
    }

    #[test]
    fn the_file_reads_back_as_the_table_it_was_written_from() {
        let n = shown();
        let back = Notation::from_json(&n.to_json()).expect("json");
        // The table, and the known splits that are a key each where the table would group the
        // keys (`ORB`): the other spellings are the dictionary keys, not the file
        assert_eq!((&back.left, &back.right, &back.middle), (&n.left, &n.right, &n.middle));
        let plain: BTreeMap<String, String> = n.outlines.iter().filter(|(raw, short)| raw == short).map(|(r, s)| (r.clone(), s.clone())).collect();
        assert!(plain.contains_key("ORB"), "orb is O R B");
        assert_eq!(back.outlines, plain);
        assert!(back.agree.is_empty());
        // An alias keymux would drop is dropped here too
        let odd = Notation::from_json(r#"{"left": {"TPH": "N", "PW": "N", "TK": "DA", "HR": "l"}, "right": {"PB": "N"}}"#).expect("json");
        assert_eq!(odd.left.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), ["L", "N"]);
        assert_eq!(odd.right.len(), 1);
    }
}
