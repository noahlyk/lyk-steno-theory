//! The vowel key `ə`: a word that starts with a vowel is `ə` plus the plain outline of the rest of
//! it (`away` `əWĀ`, `apart` `əPART`, `attack` `əTAK`, `expect` `əSXEKT`, `add` `ə-D`), and, for a
//! rest of two syllables or more, also `ə` plus the rest's one-stroke skeleton (`analysis` `əNALS`).
//! Additive: nothing is removed. A `ə` outline becomes the word's own ([`Origin::Weak`]) where the
//! word's own outline is a `*` dodge (`attack` `TA*K`, the star only telling it from `tack`), costs
//! strictly more than it less the reward in `rules/vowel-key.toml` (`age` `ə-J`, not `ĀNL`), or is
//! a brief no rule writes (`intuitive` `STRŪF`) and the `ə` outline has no more strokes and not
//! many more keys; the old outline stays as another way in. Every other `ə` outline is beside the
//! word's own ([`Origin::WeakAlternate`]). A memorized outline, a set brief, a word on the `keep`
//! list and the commonest words' briefs always stay the word's outline. No other entry has the key,
//! so these take no outline from anything; two words that come out the same (`it`, `at`) are
//! settled in a fixed order and reported.
//! See `site/reference/vowel-key.json`.

use super::{Book, Entry, Origin, best_entry_per_word, candidate_cost, keys, split_untypable, typable};
use crate::analysis::Setup;
use crate::stroke::{Stroke, render_outline};
use std::collections::HashMap;

/// The word the bare vowel key `ə` types.
const BARE_WORD: &str = "else";

const BUILT_IN: &str = include_str!("../../rules/vowel-key.toml");

/// `rules/vowel-key.toml`.
#[derive(Debug, serde::Deserialize)]
struct Settings {
    /// How much cheaper than it is a `ə` outline counts against the outline a word already has
    /// (cost units, see [`counted_cost`]); `0` asks it to be strictly cheaper
    reward: u32,
    /// Whether a brief no rule writes gives way to a `ə` outline with no more strokes
    brief: bool,
    /// How many more keys than that brief the `ə` outline may have
    brief_keys: u32,
    /// ... and at most this many keys in all
    brief_max_keys: u32,
    /// The commonest words (ranked below this) keep their briefs
    brief_min_rank: usize,
    /// Whether a rest of two syllables or more may be written as its one-stroke skeleton
    skeleton: bool,
    /// Words whose own outline a `ə` outline never replaces
    keep: Vec<String>,
}

fn settings() -> Settings {
    toml::from_str(BUILT_IN).expect("rules/vowel-key.toml parses")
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
    skeleton: bool,
}

/// One `ə` outline of a word.
pub struct Found {
    pub outline: Vec<Stroke>,
    /// `None` for an outline whose split is not recorded (see [`crate::rules::WeakLead::classic`])
    pub split: Option<crate::rules::Split>,
    /// The word's first pronunciation, written the classic way: it may replace a dodge
    pub may_lead: bool,
    /// The word's first pronunciation: it may become the word's own outline
    pub first: bool,
    /// The rest in one stroke, beside the plain reading
    pub skeleton: bool,
}

/// The `ə` outlines of `word`, the cheapest first: the first pronunciation that starts with a
/// vowel, its rest written by [`crate::rules::Rules::weak_lead`], joined, an untypable stroke split
/// in two; and, when the rest has two syllables or more and `skeleton` is on, the same with the
/// rest as one stroke ([`crate::rules::Rules::weak_skeleton`]). Empty when no pronunciation starts
/// with a vowel or the rest can't be written.
pub fn outlines(setup: &Setup, word: &str, skeleton: bool) -> Vec<Found> {
    let Some((at, sounds)) = setup.pron.get(word).and_then(|p| p.iter().enumerate().find(|(_, sounds)| setup.rules.weak_lead(word, sounds).is_some())) else {
        return Vec::new();
    };
    let finish = |lead: crate::rules::WeakLead| {
        let mut outline = lead.outline;
        setup.rules.joined(&mut outline);
        let outline = if typable(&outline) { outline } else { split_untypable(&outline)? };
        Some(Found { outline, split: lead.classic.then_some(lead.split), may_lead: at == 0 && lead.classic, first: at == 0, skeleton: false })
    };
    let mut found: Vec<Found> = setup.rules.weak_lead(word, sounds).and_then(finish).into_iter().collect();
    if skeleton
        && let Some(short) = setup.rules.weak_skeleton(word, sounds).and_then(finish)
        && short.outline.len() == 1
        && found.iter().all(|f| f.outline != short.outline)
    {
        // Its split is not recorded for the short notation: a one-stroke skeleton's groups would
        // change how the table writes other words' keys
        found.push(Found { split: None, skeleton: true, ..short });
    }
    found.sort_by_key(|f| counted_cost(&f.outline));
    found
}

/// Whether a rule writes `outline` for `word`: the plain reading, a brevity step, a spelling, a
/// voicing or a star rung of one, as against a gold outline only a dictionary lists (a brief).
pub fn derived(pools: &HashMap<&str, &[super::Candidate]>, word: &str, outline: &[Stroke]) -> bool {
    pools.get(word).is_some_and(|cs| cs.iter().any(|c| c.outline == outline && !matches!(c.origin, Origin::Brief)))
}

/// Whether `own`, a word's outline, is a `*` dodge its `ə` outline `weak` can replace: it has the
/// star and the `ə` outline does not (a star the rest needs for a sound, as in `*T` for TH, is no
/// dodge).
fn is_dodge(own: &[Stroke], weak: &[Stroke]) -> bool {
    let starred = |o: &[Stroke]| o.iter().any(|s| s.0 & Stroke::STAR != 0);
    starred(own) && !starred(weak)
}

/// Every vowel-first word's `ə` outlines (see the module doc). `words` in frequency order; `pinned`
/// is whether a word's outline is fixed (memorized, or a set brief), which a `ə` outline never
/// replaces; `derived` whether a rule writes the outline (the plain reading, a brevity step, a
/// star rung), as against a brief only a dictionary lists. The words whose outline it replaces come
/// first, then the rest, each in `words`' order, so a collision always goes the same way.
pub fn place(
    setup: &Setup,
    words: &[(&String, usize)],
    pinned: &dyn Fn(&str) -> bool,
    derived: &dyn Fn(&str, &[Stroke]) -> bool,
    book: &mut Book,
) -> Placed {
    let own: HashMap<&str, &Entry> =
        best_entry_per_word(book.entries.iter().filter(|e| !matches!(e.origin, Origin::Suffix | Origin::Backup | Origin::Phrase | Origin::Grammar)));
    let settings = settings();
    let keep: std::collections::HashSet<&str> = settings.keep.iter().map(String::as_str).collect();
    let taken = &book.taken;
    let keys_of = |o: &[Stroke]| (counted_cost(o) - 25_000 * u32::try_from(o.len()).unwrap_or(0)) / 1_000;
    // (word, outline, split, replaces a dodge, cheap enough to replace what it has)
    let found: Vec<_> = words
        .iter()
        .flat_map(|(word, _)| {
            let e = own.get(word.as_str()).filter(|e| !pinned(word) && e.origin != Origin::Memorized && !keep.contains(word.as_str()));
            outlines(setup, word, settings.skeleton).into_iter().map(move |f| {
                // Only the word's own pronunciation, written the classic way, can replace a dodge:
                // `replace` is no weak-vowel word for a second pronunciation's `ER0 P L EY1 S`
                let dodge = f.may_lead && e.is_some_and(|e| is_dodge(&e.outline, &f.outline));
                let cheaper = f.first && e.is_some_and(|e| counted_cost(&f.outline).saturating_sub(settings.reward) < counted_cost(&e.outline));
                // A brief no rule writes gives way to a `ə` outline with no more strokes, however
                // many more keys (up to `brief_keys`): the rest is spelt, the brief is learnt
                // ... unless the word's plain reading is cheaper than it and free (then that reading
                // is the better outline, and not the `ə` one)
                let plain_cheaper = || {
                    let sounds = setup.pron.get(word.as_str())?.first()?;
                    let mut plain = setup.rules.outline(word, sounds)?;
                    setup.rules.joined(&mut plain);
                    Some(typable(&plain) && (plain.len(), keys(&plain)) < (f.outline.len(), keys(&f.outline)) && !taken.contains_key(&render_outline(&plain)))
                };
                let brief = settings.brief
                    && f.first
                    && !plain_cheaper().unwrap_or(false)
                    && setup.rank.get(word.as_str()).is_some_and(|&r| r >= settings.brief_min_rank)
                    && e.is_some_and(|e| {
                        e.origin == Origin::Brief
                            && !derived(word, &e.outline)
                            && f.outline.len() <= e.outline.len()
                            && keys_of(&f.outline) <= keys_of(&e.outline) + settings.brief_keys
                            && keys_of(&f.outline) <= settings.brief_max_keys
                    });
                ((*word).clone(), f.outline, f.split, dodge, cheaper || brief, f.skeleton)
            })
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
        .map(|(word, outline, split, dodge, cheaper, skeleton)| {
            let main = *dodge || (*cheaper && commonest[&render_outline(outline)] == word);
            Want { word: word.clone(), outline: outline.clone(), split: split.clone(), main, skeleton: *skeleton }
        })
        .collect();
    // Stable: in `words`' order within each group; a skeleton that is only a way in comes after
    // every plain outline, so it never takes a text another word's plain outline wants
    wants.sort_by_key(|w| (!w.main, w.skeleton && !w.main));
    let mut placed = Placed::default();
    let mut has_main: std::collections::HashSet<String> = std::collections::HashSet::new();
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
        // One outline is a word's own; its other `ə` outlines are ways in beside it
        let main = want.main && has_main.insert(want.word.clone());
        let origin = if main { Origin::Weak } else { Origin::WeakAlternate };
        if !book.claim(&want.word, want.outline, origin) {
            if main {
                has_main.remove(&want.word);
            }
            continue;
        }
        if let Some(split) = want.split {
            book.splits.insert(text, split);
        }
        if main {
            placed.main += 1;
        } else {
            placed.alternate += 1;
        }
    }
    placed
}
