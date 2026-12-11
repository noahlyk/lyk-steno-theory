//! The weak-vowel key `'`: a word that starts with a weak (unstressed) vowel is `'` plus the plain
//! outline of the rest of it (`away` `'WĀ`, `apart` `'PART`, `attack` `'TAK`). Additive: nothing
//! is removed. Where a word's own outline is a `*` dodge (`attack` `TA*K`, the star only telling it
//! from `tack`), the `'` outline becomes its outline ([`Origin::Weak`]) and the dodge stays as
//! another way in; every other weak-vowel word gets its `'` outline beside its own
//! ([`Origin::WeakAlternate`]). A memorized outline or a set brief always stays the word's
//! outline. No other entry has the key, so these take no outline from anything; two weak-vowel
//! words that come out the same (`accept`, `except`) are settled in a fixed order and reported.
//! See `site/reference/weak-key.json`.

use super::{Book, Entry, Origin, best_entry_per_word, split_untypable, typable};
use crate::analysis::Setup;
use crate::stroke::{Stroke, render_outline};
use std::collections::HashMap;

/// What the pass did.
#[derive(Debug, Default)]
pub struct Placed {
    /// Words whose `'` outline is now their own outline, replacing a `*` dodge
    pub main: usize,
    /// Words that got their `'` outline beside their own
    pub alternate: usize,
    /// `(word, outline, holder)`: a word whose `'` outline another weak-vowel word took first
    pub collisions: Vec<(String, String, String)>,
}

/// One word's `'` outline, waiting to be placed.
struct Want {
    word: String,
    outline: Vec<Stroke>,
    split: crate::rules::Split,
    main: bool,
}

/// The `'` outline of `word`: the first pronunciation that starts with a weak vowel, written by
/// [`crate::rules::Rules::weak_lead`], joined, an untypable stroke split in two; and whether that
/// is the word's first (main) pronunciation. `None` when no pronunciation does or the rest can't
/// be written.
pub fn outline(setup: &Setup, word: &str) -> Option<(Vec<Stroke>, crate::rules::Split, bool)> {
    setup.pron.get(word)?.iter().enumerate().find_map(|(at, sounds)| {
        let (mut outline, split) = setup.rules.weak_lead(word, sounds)?;
        setup.rules.joined(&mut outline);
        let outline = if typable(&outline) { outline } else { split_untypable(&outline)? };
        Some((outline, split, at == 0))
    })
}

/// Whether `own`, a word's outline, is a `*` dodge its `'` outline `weak` can replace: it has the
/// star and the `'` outline does not (a star the rest needs for a sound, as in `*T` for TH, is no
/// dodge).
fn is_dodge(own: &[Stroke], weak: &[Stroke]) -> bool {
    let starred = |o: &[Stroke]| o.iter().any(|s| s.0 & Stroke::STAR != 0);
    starred(own) && !starred(weak)
}

/// Every weak-vowel word's `'` outline (see the module doc). `words` in frequency order; `pinned`
/// is whether a word's outline is fixed (memorized, or a set brief), which a `'` outline never
/// replaces. The words whose outline it replaces come first, then the rest, each in `words`'
/// order, so a collision always goes the same way.
pub fn place(setup: &Setup, words: &[(&String, usize)], pinned: &dyn Fn(&str) -> bool, book: &mut Book) -> Placed {
    let own: HashMap<&str, &Entry> =
        best_entry_per_word(book.entries.iter().filter(|e| !matches!(e.origin, Origin::Suffix | Origin::Backup | Origin::Phrase | Origin::Grammar)));
    let mut wants: Vec<Want> = words
        .iter()
        .filter_map(|(word, _)| {
            let (outline, split, first) = outline(setup, word)?;
            // Only the word's own pronunciation can make it its outline: `replace` is no weak-vowel
            // word for a second pronunciation's `ER0 P L EY1 S`
            let main = first
                && !pinned(word)
                && own.get(word.as_str()).is_some_and(|e| e.origin != Origin::Memorized && is_dodge(&e.outline, &outline));
            Some(Want { word: (*word).clone(), outline, split, main })
        })
        .collect();
    // Stable: in `words`' order within each group
    wants.sort_by_key(|w| !w.main);
    let mut placed = Placed::default();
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
        book.splits.insert(text, want.split);
        if want.main {
            placed.main += 1;
        } else {
            placed.alternate += 1;
        }
    }
    placed
}
