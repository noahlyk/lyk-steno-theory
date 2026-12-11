//! The vowel key `ə`: a word that starts with a vowel is `ə` plus the plain outline of the rest of
//! it (`away` `əWĀ`, `apart` `əPART`, `attack` `əTAK`, `expect` `əSXEKT`, `add` `ə-D`). Additive:
//! nothing is removed. Where a word starts with a weak (unstressed) vowel, its rest is written as a
//! word of its own, and its own outline is a `*` dodge (`attack` `TA*K`, the star only telling it
//! from `tack`), or any outline that costs strictly more than the `ə` outline less the reward in
//! `rules/vowel-key.toml` (`age` `ə-J`, not `ĀNL`), the `ə` outline becomes its outline
//! ([`Origin::Weak`]) and the old one stays as another way in; every other vowel-first word gets its `ə` outline beside its own
//! ([`Origin::WeakAlternate`]). A memorized outline or a set brief always stays the word's
//! outline. No other entry has the key, so these take no outline from anything; two words that
//! come out the same (`it`, `at`) are settled in a fixed order and reported.
//! See `site/reference/vowel-key.json`.

use super::{Book, Entry, Origin, best_entry_per_word, candidate_cost, split_untypable, typable};
use crate::analysis::Setup;
use crate::stroke::{Stroke, render_outline};
use std::collections::HashMap;

/// The word the bare vowel key `ə` types.
const BARE_WORD: &str = "else";

const BUILT_IN: &str = include_str!("../../rules/vowel-key.toml");

/// `rules/vowel-key.toml`: how much cheaper than it is a `ə` outline counts against the outline a
/// word already has (cost units, see [`counted_cost`]); `0` asks it to be strictly cheaper.
#[derive(Debug, serde::Deserialize)]
struct Settings {
    reward: u32,
}

/// The reward in `rules/vowel-key.toml`.
pub fn reward() -> u32 {
    toml::from_str::<Settings>(BUILT_IN).expect("rules/vowel-key.toml parses").reward
}

/// An outline's cost by strokes and keys alone (the two tiers of [`candidate_cost`]): the
/// ergonomic tie-break is a fraction of a key, so it never decides whether a `ə` outline replaces
/// another.
fn counted_cost(outline: &[Stroke]) -> u32 {
    candidate_cost(outline) - crate::ergonomics::weighted_outline(outline)
}

/// What the pass did.
#[derive(Debug, Default)]
pub struct Placed {
    /// Words whose `ə` outline is now their own outline, replacing a `*` dodge or a costlier outline
    pub main: usize,
    /// Words that got their `ə` outline beside their own
    pub alternate: usize,
    /// `(word, outline, holder)`: a word whose `ə` outline another word took first
    pub collisions: Vec<(String, String, String)>,
}

/// One word's `ə` outline, waiting to be placed.
struct Want {
    word: String,
    outline: Vec<Stroke>,
    /// `None` for an outline whose split is not recorded (see [`crate::rules::WeakLead::classic`])
    split: Option<crate::rules::Split>,
    main: bool,
}

/// The `ə` outline of `word`: the first pronunciation that starts with a vowel, written by
/// [`crate::rules::Rules::weak_lead`], joined, an untypable stroke split in two; and whether it may
/// become the word's own outline (the word's first pronunciation, written the classic way: see
/// [`crate::rules::WeakLead::classic`]). `None` when no pronunciation starts with a vowel or the
/// rest can't be written. The split is `None` where it is not to be recorded (see
/// [`crate::rules::WeakLead::classic`]).
pub fn outline(setup: &Setup, word: &str) -> Option<(Vec<Stroke>, Option<crate::rules::Split>, bool, bool)> {
    setup.pron.get(word)?.iter().enumerate().find_map(|(at, sounds)| {
        let lead: crate::rules::WeakLead = setup.rules.weak_lead(word, sounds)?;
        let mut outline = lead.outline;
        setup.rules.joined(&mut outline);
        let outline = if typable(&outline) { outline } else { split_untypable(&outline)? };
        Some((outline, lead.classic.then_some(lead.split), at == 0 && lead.classic, at == 0))
    })
}

/// Whether `own`, a word's outline, is a `*` dodge its `ə` outline `weak` can replace: it has the
/// star and the `ə` outline does not (a star the rest needs for a sound, as in `*T` for TH, is no
/// dodge).
fn is_dodge(own: &[Stroke], weak: &[Stroke]) -> bool {
    let starred = |o: &[Stroke]| o.iter().any(|s| s.0 & Stroke::STAR != 0);
    starred(own) && !starred(weak)
}

/// Every vowel-first word's `ə` outline (see the module doc). `words` in frequency order; `pinned`
/// is whether a word's outline is fixed (memorized, or a set brief), which a `ə` outline never
/// replaces. The words whose outline it replaces come first, then the rest, each in `words`'
/// order, so a collision always goes the same way.
pub fn place(setup: &Setup, words: &[(&String, usize)], pinned: &dyn Fn(&str) -> bool, book: &mut Book) -> Placed {
    let own: HashMap<&str, &Entry> =
        best_entry_per_word(book.entries.iter().filter(|e| !matches!(e.origin, Origin::Suffix | Origin::Backup | Origin::Phrase | Origin::Grammar)));
    let reward = reward();
    // (word, outline, split, replaces a dodge, cheap enough to replace what it has)
    let found: Vec<_> = words
        .iter()
        .filter_map(|(word, _)| {
            let (outline, split, may_lead, first) = outline(setup, word)?;
            // Only the word's own pronunciation, written the classic way, can replace a dodge:
            // `replace` is no weak-vowel word for a second pronunciation's `ER0 P L EY1 S`
            let e = own.get(word.as_str()).filter(|e| !pinned(word) && e.origin != Origin::Memorized);
            let dodge = may_lead && e.is_some_and(|e| is_dodge(&e.outline, &outline));
            let cheaper = first && e.is_some_and(|e| counted_cost(&outline).saturating_sub(reward) < counted_cost(&e.outline));
            Some(((*word).clone(), outline, split, dodge, cheaper))
        })
        .collect();
    // A rewarded outline is only the word's own where no commoner word wants the same text: a
    // rare word never takes from a commoner one
    let mut commonest: HashMap<String, &String> = HashMap::new();
    for (word, outline, ..) in &found {
        commonest.entry(render_outline(outline)).or_insert(word);
    }
    let mut wants: Vec<Want> = found
        .iter()
        .map(|(word, outline, split, dodge, cheaper)| {
            let main = *dodge || (*cheaper && commonest[&render_outline(outline)] == word);
            Want { word: word.clone(), outline: outline.clone(), split: split.clone(), main }
        })
        .collect();
    // Stable: in `words`' order within each group
    wants.sort_by_key(|w| !w.main);
    let mut placed = Placed::default();
    // The bare key types one word, beside its own outline
    if setup.pron.contains_key(BARE_WORD) && book.claim(BARE_WORD, vec![Stroke(Stroke::WEAK)], Origin::WeakAlternate) {
        placed.alternate += 1;
    }
    for want in wants {
        let text = render_outline(&want.outline);
        if let Some(holder) = book.taken.get(&text) {
            placed.collisions.push((want.word, text, holder.clone()));
            continue;
        }
        let origin = if want.main { Origin::Weak } else { Origin::WeakAlternate };
        if !book.claim(&want.word, want.outline, origin) {
            continue;
        }
        if let Some(split) = want.split {
            book.splits.insert(text, split);
        }
        if want.main {
            placed.main += 1;
        } else {
            placed.alternate += 1;
        }
    }
    placed
}
