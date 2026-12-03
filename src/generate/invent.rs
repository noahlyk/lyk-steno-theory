//! `lyk inventbrief`: a brief for any output, found the way the generator finds a word's outline.
//!
//! A word's candidates come from the same pool `generate` builds (`enumerate_candidates`: the
//! Plover and Lapwing briefs, the rules' reading, the spelling variant, every brevity step and the
//! star ladder), with the word treated as one of the commonest so every brevity step applies. A
//! word with no pronunciation (and no `--sounds`) is written by its spelling, as the name lane
//! writes a name it cannot sound out. Several words are written as a phrase: one word's
//! single-stroke outline folded into the other's first stroke (`crate::phrases`), and any
//! dictionary's phrase entry. Each candidate is then checked against the built dictionary and the
//! reserved strokes: free, only a spare (an extra, a backup or an alternate, which a brief may
//! take), or taken. See `site/reference/briefs.json`.

use super::candidates::{candidate_cost, enumerate_candidates, ranked_words, rules_texts};
use super::{Briefs, Entry, Origin, typable, uses_suffix_chord};
use crate::analysis::Setup;
use crate::stroke::{Stroke, parse_outline, render_outline};
use std::collections::{HashMap, HashSet};

/// The spelled paths tried for a word with no pronunciation, by stroke count (as the name lane).
const SPELLING_QUOTAS: [usize; 5] = [6, 4, 2, 0, 0];

/// What holds an outline already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// Nothing: the dictionary has no entry for it and it is not reserved
    Free,
    /// Only a spare way to write another word (an extra, a backup or an alternate): a brief
    /// takes it from them, as any primary does
    Spare(String),
    /// A word's own outline, a short form, a phrase, a suffix or a reserved stroke
    Taken(String),
}

/// One way to write the output.
pub struct Invented {
    pub outline: Vec<Stroke>,
    pub cost: u32,
    /// Where it came from, in a word or two
    pub from: String,
    /// One of the hand briefs' forms ([`variants`]), not a candidate the generator itself offers:
    /// listed after the generator's own of as many strokes
    pub variant: bool,
    pub holder: Holder,
    /// The outline in alias letters, as a rules file writes it ([`crate::notation::alias_spelling`])
    pub spelled: String,
    /// How much the spelling's letters follow the output's, in thousandths: the more, the easier
    /// it is to recall
    pub likeness: usize,
}

/// `outline`'s alias spelling for `text` and how closely its letters follow `text`'s.
fn spelled(setup: &Setup, outline: &[Stroke], text: &str) -> (String, usize) {
    use crate::notation::{alias_spelling, common_letters, folded};
    let spelled = alias_spelling(&setup.rules, outline, text);
    let (a, b) = (folded(&spelled), folded(text));
    let likeness = common_letters(&a, &b) * 1000 / a.len().max(b.len()).max(1);
    (spelled, likeness)
}

/// Every candidate outline for `text`, cheapest first (strokes, then keys, then comfort), each
/// with what already holds it. `sounds` stands in for the word's pronunciation (`AY1 K`).
pub fn invent(setup: &mut Setup, entries: &[Entry], reserved: &HashMap<String, String>, text: &str, sounds: Option<Vec<String>>) -> Vec<Invented> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<(Vec<Stroke>, String)> = Vec::new();
    match &words[..] {
        [] => {}
        [word] => single(setup, word, sounds, &mut found),
        _ => {
            phrase(setup, entries, &words, &mut found);
            // The phrase written as one word: its words' sounds run together, through the same
            // pool a word gets (every brevity step, the skeleton, the star ladder), so a one-stroke
            // brief is offered even where the words' own strokes cannot fold (`sea lion`).
            let sounds: Option<Vec<String>> =
                words.iter().map(|w| setup.pron.get(w.as_str()).and_then(|p| p.first()).cloned()).collect::<Option<Vec<_>>>().map(|p| p.concat());
            if let Some(sounds) = sounds {
                let mut as_one = Vec::new();
                single(setup, &words.join(" "), Some(sounds), &mut as_one);
                found.extend(as_one.into_iter().map(|(o, from)| (o, format!("as one word, {from}"))));
            }
        }
    }
    let holders = holders(entries, reserved);
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let one_stroke = variants(&found);
    let own = found.into_iter().map(|(o, f)| (o, f, false));
    for (mut outline, from, variant) in own.chain(one_stroke.into_iter().map(|(o, f)| (o, f, true))) {
        setup.rules.joined(&mut outline);
        // A brief is struck, not marked: the star-marker strokes the ladder adds are left out
        if !typable(&outline) || uses_suffix_chord(&outline) || outline.iter().any(|s| s.is_marker()) {
            continue;
        }
        let key = render_outline(&outline);
        if !seen.insert(key.clone()) {
            continue;
        }
        let holder = holders.get(&key).cloned().unwrap_or(Holder::Free);
        // The text itself already written this way is not a clash
        let holder = match holder {
            Holder::Taken(w) | Holder::Spare(w) if w == words.join(" ") => Holder::Free,
            other => other,
        };
        out.push(Invented { cost: candidate_cost(&outline), outline, from, variant, holder, spelled: String::new(), likeness: 0 });
    }
    let free_one = |c: &Invented| c.outline.len() == 1 && !matches!(c.holder, Holder::Taken(_));
    if !out.iter().any(free_one) {
        let nearest = nearest_free(&out, &holders, &mut seen);
        out.extend(nearest);
    }
    for c in &mut out {
        (c.spelled, c.likeness) = spelled(setup, &c.outline, text);
    }
    // Strokes first, then a free stroke before another word's spare, then the one whose letters
    // follow the output's most (easiest to recall: `sea lion` `SLOIN` before `*N`), then the
    // generator's own before the hand forms, then cost
    let spare = |c: &Invented| matches!(c.holder, Holder::Spare(_));
    let rank = |c: &Invented| (c.outline.len(), spare(c), std::cmp::Reverse(c.likeness), c.variant, c.cost);
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| render_outline(&a.outline).cmp(&render_outline(&b.outline))));
    out
}

/// Most one-stroke options [`nearest_free`] offers.
const NEAREST: usize = 5;

/// When no candidate gives a free stroke: the cheapest free strokes one key away from a candidate's
/// one-stroke form (or the first stroke of a longer one), else two keys away, so every output gets
/// a one-stroke brief. A key added or dropped, never the join key or the number bar.
fn nearest_free(found: &[Invented], holders: &HashMap<String, Holder>, seen: &mut HashSet<String>) -> Vec<Invented> {
    let seeds: Vec<(u32, String)> = found
        .iter()
        .filter_map(|c| c.outline.first().map(|s| (s.keys().0, c.from.clone())))
        .filter(|(k, _)| *k != 0)
        .collect();
    let keys: Vec<u32> = (1..=22).map(|i| 1u32 << i).collect();
    for away in 1..=2 {
        let mut near: Vec<Invented> = Vec::new();
        for (seed, from) in &seeds {
            let flips: Vec<u32> = if away == 1 {
                keys.clone()
            } else {
                keys.iter().enumerate().flat_map(|(i, &a)| keys[i + 1..].iter().map(move |&b| a | b)).collect()
            };
            for flip in flips {
                let outline = vec![Stroke(seed ^ flip)];
                let key = render_outline(&outline);
                if outline[0].0 == 0 || !typable(&outline) || uses_suffix_chord(&outline) || seen.contains(&key) || holders.contains_key(&key) {
                    continue;
                }
                seen.insert(key);
                let how = if away == 1 { "one key changed" } else { "two keys changed" };
                near.push(Invented {
                    cost: candidate_cost(&outline),
                    outline,
                    from: format!("{from}, {how}"),
                    variant: true,
                    holder: Holder::Free,
                    spelled: String::new(),
                    likeness: 0,
                });
            }
        }
        if !near.is_empty() {
            near.sort_by_key(|c| c.cost);
            near.truncate(NEAREST);
            return near;
        }
    }
    Vec::new()
}

/// The one-stroke forms the hand briefs of `rules/briefs.toml` are made of, from every candidate:
/// a stroke's vowel dropped (`want` `W-T`), its onset alone or its coda alone (`go` `-G`, `all`
/// `-L`), another vowel for the same consonants (`one` `WUPB`, `won` keeping `WOPB`), several
/// strokes written as one where their keys fit in steno order, and each of those with the star.
fn variants(found: &[(Vec<Stroke>, String)]) -> Vec<(Vec<Stroke>, String)> {
    let mut out = Vec::new();
    for (outline, from) in found {
        let mut ones: Vec<(u32, &str)> = Vec::new();
        if let [stroke] = outline[..] {
            let keys = stroke.keys().0 & !Stroke::STAR;
            ones.extend([(keys & !Stroke::VOWELS, "vowel dropped"), (keys & Stroke::LEFT, "onset only"), (keys & Stroke::RIGHT, "coda only")]);
            if keys & Stroke::VOWELS != 0 {
                ones.extend(vowel_sets().map(|v| (keys & !Stroke::VOWELS | v, "vowel swapped")));
            }
            ones.retain(|&(k, _)| k != 0 && k != keys);
        } else if let Some(keys) = in_one(outline) {
            ones.push((keys, "in one stroke"));
            ones.push((keys & !Stroke::VOWELS, "in one stroke, vowels dropped"));
        }
        for (keys, how) in ones {
            out.push((vec![Stroke(keys)], format!("{from}, {how}")));
            out.push((vec![Stroke(keys | Stroke::STAR)], format!("{from}, {how}, star")));
        }
        if let [stroke] = outline[..]
            && stroke.0 & Stroke::STAR == 0
        {
            out.push((vec![Stroke(stroke.keys().0 | Stroke::STAR)], format!("{from}, star")));
        }
    }
    out
}

/// Every non-empty set of the four vowel keys (`A`, `O`, `E`, `U`).
fn vowel_sets() -> impl Iterator<Item = u32> {
    let bits: Vec<u32> = (0..32).map(|i| 1u32 << i).filter(|b| Stroke::VOWELS & b != 0).collect();
    (1u32..16).map(move |set| bits.iter().enumerate().filter(|(i, _)| set & (1 << i) != 0).map(|(_, b)| b).sum())
}

/// Every stroke's keys of `outline` pressed at once, when no key repeats and each stroke's keys
/// all come after the one before's in steno order.
fn in_one(outline: &[Stroke]) -> Option<u32> {
    let mut keys = Stroke(0);
    for stroke in outline {
        let next = stroke.keys();
        if next.is_marker() || keys.0 & next.0 != 0 {
            return None;
        }
        if let (Some(high), Some(low)) = (keys.highest(), next.lowest())
            && high >= low
        {
            return None;
        }
        keys = Stroke(keys.0 | next.0);
    }
    (keys.0 != 0).then_some(keys.0)
}

/// A single word: the generator's own candidate pool, else its spelling.
fn single(setup: &mut Setup, word: &str, sounds: Option<Vec<String>>, found: &mut Vec<(Vec<Stroke>, String)>) {
    if let Some(sounds) = sounds {
        setup.pron.insert(word.to_owned(), vec![sounds]);
    }
    // Ranked first, so every brevity step and the unfaithful gold briefs apply
    setup.rank.insert(word.to_owned(), 0);
    let ranked = ranked_words(setup, usize::MAX);
    let texts = rules_texts(setup, &ranked);
    let briefs = Briefs::none();
    for candidate in enumerate_candidates(setup, &briefs, word, &texts) {
        found.push((candidate.outline, origin_name(candidate.origin)));
    }
    if !setup.pron.contains_key(word) && crate::names::spellable(word) {
        let rules = &setup.rules;
        for (_, outline) in rules.orthographic_paths(word, &SPELLING_QUOTAS).into_iter().chain(rules.spelled_remainder(word, &SPELLING_QUOTAS)) {
            found.push((outline, "spelling".to_owned()));
        }
    }
}

/// Several words: every dictionary's phrase entry, then each word's one-stroke outline folded
/// into the first stroke of the rest (two words), as the phrase pass merges a bigram.
fn phrase(setup: &Setup, entries: &[Entry], words: &[String], found: &mut Vec<(Vec<Stroke>, String)>) {
    let text = words.join(" ");
    let mut written: Vec<Vec<Stroke>> = setup.gold.phrases.get(&text).into_iter().flatten().filter_map(|o| parse_outline(o)).collect();
    written.sort_by_key(|o| candidate_cost(o));
    found.extend(written.into_iter().map(|o| (o, "another theory's phrase".to_owned())));
    let outlines = |word: &str| -> Vec<&[Stroke]> {
        let word = super::entry_word(word);
        entries.iter().filter(|e| e.word == word && is_own(e.origin)).map(|e| &e.outline[..]).collect()
    };
    if let [w1, w2] = words {
        for (filler, host) in [(w1, w2), (w2, w1)] {
            for one in outlines(filler).into_iter().filter(|o| o.len() == 1) {
                for host in outlines(host) {
                    if let Some(merged) = crate::phrases::merge_into_host_first_stroke(one[0], host) {
                        found.push((merged, "the words' strokes folded".to_owned()));
                    }
                }
            }
        }
    }
    // One stroke from the words' own outlines: the other words' onsets folded onto the last
    // word's first stroke (`sea lion` S + `lion`), and the first word's stroke with the last's coda
    let primary = |word: &str| outlines(word).into_iter().min_by_key(|o| candidate_cost(o)).map(|o| o[0].keys().0);
    let strokes: Option<Vec<u32>> = words.iter().map(|w| primary(w)).collect();
    if let Some(strokes) = strokes
        && let (Some(&first), Some(&last)) = (strokes.first(), strokes.last())
    {
        let onsets = |ws: &[u32]| ws.iter().fold(0, |a, s| a | (s & Stroke::LEFT));
        let folds = [
            (onsets(&strokes[..1]) | last, "first word's onset on the last word"),
            (onsets(&strokes[..strokes.len() - 1]) | last, "each word's onset on the last word"),
            ((first & !Stroke::RIGHT) | (last & Stroke::RIGHT), "first word, last word's coda"),
        ];
        for (keys, how) in folds {
            found.push((vec![Stroke(keys)], format!("folded: {how}")));
            found.push((vec![Stroke(keys ^ Stroke::STAR)], format!("folded: {how}, star")));
        }
    }
    // The words one after another, the fallback any phrase has
    let firsts: Option<Vec<Stroke>> = words.iter().map(|w| outlines(w).into_iter().min_by_key(|o| candidate_cost(o)).map(<[Stroke]>::to_vec)).collect::<Option<Vec<_>>>().map(|parts| parts.concat());
    if let Some(outline) = firsts {
        found.push((outline, "word by word".to_owned()));
    }
}

/// Whether an entry is one of its word's own outlines (not a backup or a spare).
const fn is_own(origin: Origin) -> bool {
    !matches!(origin, Origin::Backup | Origin::Extra | Origin::Alternate | Origin::Phrase | Origin::Grammar | Origin::Suffix)
}

/// What holds each outline: the dictionary's entries and the reserved strokes.
fn holders(entries: &[Entry], reserved: &HashMap<String, String>) -> HashMap<String, Holder> {
    let mut map: HashMap<String, Holder> = HashMap::new();
    for e in entries {
        let key = render_outline(&e.outline);
        let holder = if matches!(e.origin, Origin::Extra | Origin::Backup | Origin::Alternate) {
            Holder::Spare(e.word.clone())
        } else {
            Holder::Taken(e.word.clone())
        };
        // A real holder outranks a spare one
        match map.get(&key) {
            Some(Holder::Taken(_)) => {}
            _ => {
                map.insert(key, holder);
            }
        }
    }
    for (outline, what) in reserved {
        map.insert(outline.clone(), Holder::Taken(what.clone()));
    }
    map
}

/// An origin in a word or two.
fn origin_name(origin: Origin) -> String {
    match origin {
        Origin::Brief => "Plover/Lapwing brief".to_owned(),
        Origin::Rules => "rules".to_owned(),
        Origin::Short(step) => format!("brevity ({step:?})").to_lowercase(),
        Origin::Spelling => "spelling variant".to_owned(),
        Origin::Voicing => "-S for -Z".to_owned(),
        Origin::Ladder(n) => format!("ladder {n}"),
        Origin::Family => "family".to_owned(),
        other => format!("{other:?}").to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_holder_outranks_a_spare_and_reserved_outranks_all() {
        let entry = |word: &str, outline: &str, origin| Entry { word: word.into(), outline: parse_outline(outline).unwrap(), origin };
        let entries = [entry("cat", "KAT", Origin::Extra), entry("kat", "KAT", Origin::Rules), entry("dog", "TKOG", Origin::Backup)];
        let reserved = HashMap::from([("TKOG".to_owned(), "reserved (punctuation)".to_owned())]);
        let map = holders(&entries, &reserved);
        assert_eq!(map["KAT"], Holder::Taken("kat".into()));
        assert_eq!(map["TKOG"], Holder::Taken("reserved (punctuation)".into()));
    }

    #[test]
    fn every_output_gets_a_free_one_stroke_option() {
        let mut setup = crate::analysis::Setup::load(std::path::Path::new("data"), None, Some(100_000)).expect("setup loads");
        let entries = &crate::dictionary_fixture::generated().entries;
        let reserved = crate::generate::reserved_outlines().unwrap();
        for text in ["sea lion", "good morning everyone", "supercalifragilistic", "the"] {
            let found = invent(&mut setup, entries, &reserved, text, None);
            assert!(
                found.iter().any(|c| c.outline.len() == 1 && !matches!(c.holder, Holder::Taken(_))),
                "{text}: no free one-stroke option"
            );
        }
    }

    #[test]
    fn strokes_go_in_one_only_in_steno_order() {
        let keys = |o: &str| in_one(&parse_outline(o).unwrap());
        assert_eq!(keys("KAT/+-S").map(|k| render_outline(&[Stroke(k)])), Some("KATS".to_owned()));
        assert_eq!(keys("TKPW/+O"), parse_outline("TKPWO").map(|o| o[0].0));
        assert_eq!(keys("KAT/+KAT"), None);
        assert_eq!(keys("-T/+KA"), None);
    }

    #[test]
    fn a_stroke_offers_its_skeleton_onset_coda_and_star() {
        let found = vec![(parse_outline("WAPBT").unwrap(), "rules".to_owned())];
        let texts: Vec<String> = variants(&found).into_iter().map(|(o, _)| render_outline(&o)).collect();
        for want in ["W-PBT", "W", "-PBT", "WA*PBT", "W*PBT", "WUPBT", "WAOEUPBT"] {
            assert!(texts.contains(&want.to_owned()), "{want} in {texts:?}");
        }
    }
}
