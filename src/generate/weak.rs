//! The vowel key `ə`: a word that starts with a vowel is `ə` plus the plain outline of the rest of
//! it (`away` `əWĀ`, `apart` `əPART`, `attack` `əTAK`, `expect` `əSXEKT`, `add` `ə-D`), and, for a
//! rest of two syllables or more, also `ə` plus the rest's one-stroke skeleton (`analysis` `əNALS`).
//! Additive: nothing is removed. A `ə` outline becomes the word's own ([`Origin::Weak`]) where the
//! word's own outline is a `*` dodge (`attack` `TA*K`, the star only telling it from `tack`), costs
//! strictly more than it less the reward in `rules/vowel-key.toml` (`age` `ə-J`, not `ĀNL`), or
//! hides the first vowel (a brief no rule writes, `effect` `FET`, or a shortening step's outline,
//! `allow` `LOU`) and the `ə` outline has no more strokes and not many more keys; a family member
//! follows a stem whose outline became a `ə` outline (`effects` `əFEKTS`). The old outline stays
//! as another way in. Every other `ə` outline is beside the word's own
//! ([`Origin::WeakAlternate`]). A memorized outline, a set brief, a word on the `keep` list and the
//! commonest words' briefs always stay the word's outline. No other entry has the key, so these
//! take no outline from anything; two words that come out the same (`it`, `at`) are settled by
//! frequency and reported, the rarer one getting its outline with the star where that is free.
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
#[serde(deny_unknown_fields)]
struct Settings {
    /// How much cheaper than it is a `ə` outline counts against the outline a word already has
    /// (cost units, see [`counted_cost`]); `0` asks it to be strictly cheaper
    reward: u32,
    /// Whether a brief no rule writes gives way to a `ə` outline with no more strokes
    brief: bool,
    /// Whether a shortening step's outline (it drops the first vowel: `allow` `LOU`) gives way too
    short: bool,
    /// How many more keys than the outline it replaces a `ə` outline may have
    extra_keys: u32,
    /// How many keys more still a `ə` outline that is the plain outline of the rest may have (the
    /// `ə` key forgiven: such an outline counts as if it were spelt)
    plain_bonus: u32,
    /// ... and at most this many keys in all
    max_keys: u32,
    /// The commonest words (ranked below this) keep their briefs and shortened outlines
    min_rank: usize,
    /// Whether a rest of two syllables or more may be written as its one-stroke skeleton
    skeleton: bool,
    /// Whether a family member follows a stem whose own outline is now a `ə` outline
    family: bool,
    /// Whether a word whose `ə` outline a commoner word holds gets it with the star
    star: bool,
    /// Whether a word that would only have a `ə` outline as another way in yields it to a rarer word
    /// that would make it its own (else the commoner word has it either way)
    yield_alternates: bool,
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
    /// ... of which family members that followed their stem
    pub family: usize,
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

/// The rule that writes `outline` for `word`, if one does: the plain reading, a brevity step, a
/// spelling, a voicing or a star rung of one (a shortening step first), as against a gold outline
/// only a dictionary lists (a brief, `None`).
pub fn rule_origin(pools: &HashMap<&str, &[super::Candidate]>, word: &str, outline: &[Stroke]) -> Option<Origin> {
    let mut matching = pools.get(word)?.iter().filter(|c| c.outline == outline && !matches!(c.origin, Origin::Brief)).map(|c| c.origin);
    let first = matching.next()?;
    Some(std::iter::once(first).chain(matching).find(|o| hides_vowel(*o)).unwrap_or(first))
}

/// A shortening step that drops a vowel-first word's first vowel (every step but the fold, which
/// only reorders keys).
fn hides_vowel(origin: Origin) -> bool {
    matches!(origin, Origin::Short(step) if step != crate::rules::Step::Fold)
}

/// Whether `own`, a word's outline, is a `*` dodge its `ə` outline `weak` can replace: it has the
/// star and the `ə` outline does not (a star the rest needs for a sound, as in `*T` for TH, is no
/// dodge).
fn is_dodge(own: &[Stroke], weak: &[Stroke]) -> bool {
    let starred = |o: &[Stroke]| o.iter().any(|s| s.0 & Stroke::STAR != 0);
    starred(own) && !starred(weak)
}

/// How a word's own outline stands against its `ə` outline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// A brief only a dictionary lists
    Brief,
    /// A shortening step's outline, which drops the first vowel
    Short,
    /// Anything else a rule writes (the plain reading, a spelling, a family shape)
    Plain,
}

fn kind(own: &Entry, rule: Option<Origin>) -> Kind {
    match (own.origin, rule) {
        (Origin::Brief, None) => Kind::Brief,
        (Origin::Brief, Some(o)) | (o, _) if hides_vowel(o) => Kind::Short,
        _ => Kind::Plain,
    }
}

/// The keys of `outline`, the `ə` key among them.
fn keys_of(outline: &[Stroke]) -> u32 {
    (counted_cost(outline) - 25_000 * u32::try_from(outline.len()).unwrap_or(0)) / 1_000
}

/// Every vowel-first word's `ə` outlines (see the module doc). `words` in frequency order; `pinned`
/// is whether a word's outline is fixed (memorized, or a set brief), which a `ə` outline never
/// replaces; `rule_origin` which rule writes an outline (see [`rule_origin`]); `links` the family
/// links (see [`crate::family`]). The words whose outline it replaces come first, then the family
/// members of those that follow them, then the rest, each in `words`' order, so a collision always
/// goes the same way.
pub fn place(
    setup: &Setup,
    words: &[(&String, usize)],
    pinned: &dyn Fn(&str) -> bool,
    rule_origin: &dyn Fn(&str, &[Stroke]) -> Option<Origin>,
    links: &HashMap<String, crate::family::Link>,
    book: &mut Book,
) -> Placed {
    let own: HashMap<&str, &Entry> =
        best_entry_per_word(book.entries.iter().filter(|e| !matches!(e.origin, Origin::Suffix | Origin::Backup | Origin::Phrase | Origin::Grammar)));
    let settings = settings();
    let keep: std::collections::HashSet<&str> = settings.keep.iter().map(String::as_str).collect();
    let taken = &book.taken;
    let movable = |word: &str| own.get(word).copied().filter(|e| !pinned(word) && !matches!(e.origin, Origin::Memorized | Origin::Preferred) && !keep.contains(word));
    // Whether `f` may replace `e` by its keys: no more strokes, at most `extra_keys` more keys (a
    // plain rest `plain_bonus` more still), `max_keys` at most
    let affordable = |f: &Found, own: &[Stroke]| {
        let allowance = settings.extra_keys + if f.skeleton { 0 } else { settings.plain_bonus };
        f.outline.len() <= own.len() && keys_of(&f.outline) <= keys_of(own) + allowance && keys_of(&f.outline) <= settings.max_keys
    };
    // The own outline of every word a `ə` outline may replace, for the family pass
    let movable_own: HashMap<String, Vec<Stroke>> =
        if settings.family { words.iter().filter_map(|(w, _)| movable(w).map(|e| ((*w).clone(), e.outline.clone()))).collect() } else { HashMap::new() };
    // (word, outline, split, replaces a dodge, cheap enough to replace what it has, skeleton)
    let found: Vec<_> = words
        .iter()
        .flat_map(|(word, _)| {
            let e = movable(word);
            outlines(setup, word, settings.skeleton).into_iter().map(move |f| {
                // Only the word's own pronunciation, written the classic way, can replace a dodge:
                // `replace` is no weak-vowel word for a second pronunciation's `ER0 P L EY1 S`
                let dodge = f.may_lead && e.is_some_and(|e| is_dodge(&e.outline, &f.outline) && f.outline.len() <= e.outline.len());
                let cheaper = f.first && e.is_some_and(|e| counted_cost(&f.outline).saturating_sub(settings.reward) < counted_cost(&e.outline));
                // A brief no rule writes, or a shortening step's outline that drops the first vowel,
                // gives way to a `ə` outline with no more strokes and not many more keys: the rest is
                // spelt, the brief is learnt ... unless the word's plain reading is cheaper than it
                // and free (then that reading is the better outline, and not the `ə` one)
                let plain_cheaper = || {
                    let sounds = setup.pron.get(word.as_str())?.first()?;
                    let mut plain = setup.rules.outline(word, sounds)?;
                    setup.rules.joined(&mut plain);
                    Some(typable(&plain) && (plain.len(), keys(&plain)) < (f.outline.len(), keys(&f.outline)) && !taken.contains_key(&render_outline(&plain)))
                };
                let gives_way = f.first
                    && setup.rank.get(word.as_str()).is_some_and(|&r| r >= settings.min_rank)
                    && e.is_some_and(|e| {
                        let k = kind(e, rule_origin(word, &e.outline));
                        ((k == Kind::Brief && settings.brief) || (k == Kind::Short && settings.short)) && affordable(&f, &e.outline)
                    })
                    && !plain_cheaper().unwrap_or(false);
                ((*word).clone(), f.outline, f.split, dodge, cheaper || gives_way, f.skeleton)
            })
        })
        .collect();
    // A rewarded outline is the word's own only where no commoner word makes the same text its own:
    // a rare word never takes from a commoner one. A word that would only have it as another way in
    // takes nothing from a word that would make it its own.
    let mut commonest: HashMap<String, &String> = HashMap::new();
    for (word, outline, _, dodge, cheaper, _) in &found {
        if *dodge || *cheaper || !settings.yield_alternates {
            commonest.entry(render_outline(outline)).or_insert(word);
        }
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
    let mut has_main: HashMap<String, Vec<Stroke>> = HashMap::new();
    // The bare key types one word, beside its own outline
    if setup.pron.contains_key(BARE_WORD) && book.claim(BARE_WORD, vec![Stroke(Stroke::WEAK)], Origin::WeakAlternate) {
        placed.alternate += 1;
    }
    // Order: the outlines that become their word's own, then the family members that follow them,
    // then every other `ə` outline; last the ways in nobody's own reading wants (a stem plus its
    // ending, a starred `ə` outline), so they never take a text another word's `ə` outline needs
    let (mains, rest): (Vec<Want>, Vec<Want>) = wants.into_iter().partition(|w| w.main);
    let mut late: Vec<(String, Vec<Stroke>)> = Vec::new();
    for want in mains {
        claim(want, book, &mut has_main, &mut placed, settings.star, &mut late);
    }
    if settings.family {
        let wanted = |text: &str, word: &str| commonest.get(text).is_none_or(|w| w.as_str() == word);
        follow_stems(setup, words, links, &movable_own, &has_main.clone(), book, &mut has_main, &mut placed, &affordable, &wanted, settings.skeleton, &mut late);
    }
    for want in rest {
        claim(want, book, &mut has_main, &mut placed, settings.star, &mut late);
    }
    for (word, outline) in late {
        if book.claim(&word, outline, Origin::WeakAlternate) {
            placed.alternate += 1;
        }
    }
    placed
}

/// Places one `ə` outline: the word's own if it is the first it gets as its own, else a way in. A
/// text a commoner word holds is a collision; with `star`, the word gets it with the star instead
/// (a way in only).
fn claim(want: Want, book: &mut Book, has_main: &mut HashMap<String, Vec<Stroke>>, placed: &mut Placed, star: bool, late: &mut Vec<(String, Vec<Stroke>)>) {
    let text = render_outline(&want.outline);
    if let Some(holder) = book.taken.get(&text) {
        placed.collisions.push((want.word.clone(), text, holder.clone()));
        let mut starred = want.outline.clone();
        if star && starred[0].0 & Stroke::STAR == 0 {
            starred[0].0 |= Stroke::STAR;
            if typable(&starred) {
                late.push((want.word, starred));
            }
        }
        return;
    }
    // One outline is a word's own; its other `ə` outlines are ways in beside it
    let main = want.main && !has_main.contains_key(&want.word);
    let origin = if main { Origin::Weak } else { Origin::WeakAlternate };
    if !book.claim(&want.word, want.outline.clone(), origin) {
        return;
    }
    if let Some(split) = want.split {
        book.splits.insert(text, split);
    }
    if main {
        has_main.insert(want.word, want.outline);
        placed.main += 1;
    } else {
        placed.alternate += 1;
    }
}

/// Every family member of a stem whose own outline is now a `ə` outline (`effect` `əFEKT`): it
/// gets its stem's `ə` outline plus the ending's stroke as a way in (`effected` `əFEKT/+-D`), and
/// its own outline follows the stem's (the stem's shape with the ending's keys, `əFEKTD`, else its
/// own cheapest `ə` outline, `effects` `əFEKTS`) where that has no more strokes and not many more
/// keys than the one it has (`affordable`). A member pinned, memorized or kept stays as it is.
#[allow(clippy::too_many_arguments)]
fn follow_stems(
    setup: &Setup,
    words: &[(&String, usize)],
    links: &HashMap<String, crate::family::Link>,
    movable: &HashMap<String, Vec<Stroke>>,
    stems: &HashMap<String, Vec<Stroke>>,
    book: &mut Book,
    has_main: &mut HashMap<String, Vec<Stroke>>,
    placed: &mut Placed,
    affordable: &dyn Fn(&Found, &[Stroke]) -> bool,
    wanted: &dyn Fn(&str, &str) -> bool,
    skeleton: bool,
    late: &mut Vec<(String, Vec<Stroke>)>,
) {
    let mut follows: Vec<(String, Vec<Stroke>, bool)> = Vec::new();
    for (word, _) in words {
        let Some(link) = links.get(word.as_str()).filter(|l| l.is_family()) else { continue };
        let Some(stem) = stems.get(&link.stem) else { continue };
        let mut composed = stem.clone();
        composed.extend_from_slice(&link.strokes);
        setup.rules.joined(&mut composed);
        if has_main.contains_key(word.as_str()) {
            follows.push(((*word).clone(), composed, false));
            continue;
        }
        let Some(e) = movable.get(word.as_str()) else {
            follows.push(((*word).clone(), composed, false));
            continue;
        };
        let shaped = crate::family::chain(links, word)
            .filter(|(root, _)| *root == link.stem.as_str() || stems.contains_key(*root))
            .and_then(|(root, keys)| stems.get(root).map(|r| crate::family::shapes(r, keys)))
            .unwrap_or_default()
            .into_iter()
            .filter(|s| typable(s) && !super::uses_suffix_chord(s))
            .map(|outline| Found { outline, split: None, may_lead: false, first: true, skeleton: false });
        let mut options: Vec<Found> = shaped.chain(outlines(setup, word, skeleton).into_iter().filter(|f| f.first)).collect();
        options.sort_by_key(|f| counted_cost(&f.outline));
        let best = options.into_iter().find(|f| {
            let text = render_outline(&f.outline);
            affordable(f, e) && !book.taken.contains_key(&text) && wanted(&text, word)
        });
        if let Some(best) = best {
            follows.push(((*word).clone(), best.outline, true));
        }
        follows.push(((*word).clone(), composed, false));
    }
    for (word, outline, main) in follows {
        if !main {
            late.push((word, outline));
            continue;
        }
        if has_main.contains_key(&word) || !book.claim(&word, outline.clone(), Origin::Weak) {
            continue;
        }
        has_main.insert(word, outline);
        placed.main += 1;
        placed.family += 1;
    }
}
