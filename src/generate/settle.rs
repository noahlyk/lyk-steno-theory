//! Settling every word's primary outline: each word gets exactly one of its candidates, no two
//! words the same text, at the least total cost weighted by how often each word is said.
//!
//! A pass settles in two steps. **Peeling** settles every word whose cheapest candidate's text no
//! other unsettled word has anywhere in its list: it can't cost anyone anything. That never takes
//! a text another unsettled word holds, so the lists left behind never change and one worklist
//! pass over how many words hold each text reaches the fixed point. What is left, the contested
//! words, splits into connected components (words linked by a shared text), each solved exactly
//! by min-cost matching ([`super::solver`]); components can't affect each other.
//!
//! Passes repeat over **family offers** (see `site/reference/syllables.json`): after the first, every family
//! member is offered its root's settled outline with its endings' keys (`Origin::Family`), every
//! root is held to its first-pass outline (moving only to something strictly cheaper), and the
//! whole dictionary is settled again from the same start, until the offers stop changing. Then
//! the `LOCK_TOP` commonest words are locked exactly and one final pass runs with every rarer
//! word's skeleton short form in (see `site/reference/brevity.json`). Last, any word on a worse outline than
//! one of its own candidates nobody holds moves to it.

use super::candidates::{Candidate, candidate_cost};
use super::solver::{no_match_cost, solve_contested};
use super::{Book, Entry, FAMILY_DISCOUNT, Origin, typable, uses_suffix_chord};
use crate::analysis::Setup;
use crate::family::{Link, PrefixLink};
use crate::rules::Step;
use crate::stroke::{Stroke, render_outline};
use std::collections::{HashMap, HashSet};

/// Settling passes at most. Family roots are held after the first, so the offers settle within a
/// pass or two after that.
const MAX_FAMILY_PASSES: usize = 4;
/// The commonest words are locked to their settled outlines before the final settling pass, the
/// one in which every word past `SKELETON_LATE_RANK` gets its one-stroke skeleton.
const LOCK_TOP: usize = 5_000;
/// A word ranked past this gets its `skeleton` short form only in the final pass, once the
/// `LOCK_TOP` commonest words are locked, so the earlier passes settle as they did before every
/// word had one.
const SKELETON_LATE_RANK: usize = 8_000;

/// Every word that competes for a primary, with its candidates (enumerated once) and each
/// candidate's text (rendered once).
pub struct Pools<'a> {
    pub words: Vec<&'a str>,
    pub ranks: Vec<usize>,
    pub candidates: Vec<Vec<Candidate>>,
    pub texts: Vec<Vec<String>>,
    /// Words ranked below this are the core vocabulary; the words after it (what the gold
    /// dictionaries vouch for past the frequency cut) are settled with them but not counted
    /// toward the guards on how much the solver has to arbitrate.
    pub common: usize,
    /// How often each word is said, at least once, divided by `MEMORIZED_WEIGHT_DIVISOR` for a
    /// memorized word: the weight the solver charges its candidates with (see `problem`).
    pub weights: Vec<u64>,
    /// Whether each word has memorized outlines (`rules/memorized.toml`): its weight is already
    /// divided down, and it takes no extras the commoner words gave up (see `fill::extras`).
    pub memorized: Vec<bool>,
    /// The one-stroke texts a common word keeps for its extras (`fill::reserved_extras`), with the
    /// count of the commonest word that keeps each.
    pub reserved: HashMap<String, u64>,
    /// Which words have no use in ordinary prose (`crate::prose`): only their star outlines compete.
    pub no_prose: Vec<bool>,
    /// Which words the `pr` step writes (`site/reference/pr-words.json`): a family shape counts
    /// [`super::PR_DISCOUNT`] and [`FAMILY_DISCOUNT`] cheaper for them, so it outbids their own
    /// `pr` outline, and they take no bonus short form.
    pub pr: Vec<bool>,
}

/// A word this many times rarer than the one that keeps a stroke for its extras does not settle
/// on that stroke (`ease` keeps `AOEZ`; `ees` does not take it) ...
pub const RESERVE_RATIO: u64 = 30;
/// ... but only a word said no more often than this: a word people use never gives up its stroke.
const RESERVE_MAX_COUNT: u64 = 200;

impl<'a> Pools<'a> {
    pub fn new(
        words: Vec<(&'a str, usize)>,
        candidates: Vec<Vec<Candidate>>,
        common: usize,
        weights: Vec<u64>,
        reserved: HashMap<String, u64>,
    ) -> Self {
        let texts = candidates.iter().map(|list| list.iter().map(|c| render_outline(&c.outline)).collect()).collect();
        let (words, ranks): (Vec<&str>, Vec<usize>) = words.into_iter().unzip();
        let no_prose = vec![false; words.len()];
        let memorized = vec![false; words.len()];
        let pr = vec![false; words.len()];
        Self { words, ranks, candidates, texts, common, weights, memorized, reserved, no_prose, pr }
    }

    /// Whether the `i`th word leaves `text` alone: a rare word (said at most `RESERVE_MAX_COUNT`
    /// times) and a stroke kept for the extras of a word at least `RESERVE_RATIO` times as common.
    pub fn barred(&self, i: usize, text: &str) -> bool {
        self.weights[i] <= RESERVE_MAX_COUNT
            && self.reserved.get(text).is_some_and(|&by| by >= RESERVE_RATIO.saturating_mul(self.weights[i]))
    }

    /// Each word with its candidates.
    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &[Candidate])> {
        self.words.iter().copied().zip(self.candidates.iter().map(Vec::as_slice))
    }
}

/// The family links that shape the offers: see `crate::family`.
pub struct Families<'a> {
    pub links: &'a HashMap<String, Link>,
    pub prefixes: &'a HashMap<String, PrefixLink>,
}

/// What settling leaves besides the entries: the last pass's family offers (the extras pass offers
/// them again) and how many words the solver had to arbitrate in it.
pub struct Settled {
    pub offers: HashMap<String, Vec<Vec<Stroke>>>,
    pub contested: usize,
    /// The strokes rare words gave up for a commoner word's extras (see [`release`]).
    pub released: HashSet<String>,
}

/// A text and the cost it was settled at: a family root's or a locked word's hold on its outline.
type Hold = (String, u32);

/// The holds a pass settles under: see the module doc.
#[derive(Default)]
struct Holds {
    roots: HashMap<String, Hold>,
    locked: HashMap<String, Hold>,
    /// Every held text: nobody but its holder may take one.
    texts: HashSet<String>,
    /// The last pass: the commonest words are locked and every skeleton competes.
    last: bool,
}

pub fn settle(setup: &Setup, pools: &Pools, families: &Families, book: &mut Book) -> Settled {
    let base = book.mark();
    let rank_of: HashMap<&str, usize> = pools.words.iter().copied().zip(pools.ranks.iter().copied()).collect();
    let mut holds = Holds::default();
    let mut offers: HashMap<String, Vec<Vec<Stroke>>> = HashMap::new();
    let mut contested = 0;
    let core: HashSet<&str> = pools
        .words
        .iter()
        .zip(&pools.ranks)
        .filter(|&(w, &r)| r < pools.common && setup.pron.contains_key(*w))
        .map(|(w, _)| *w)
        .collect();
    for pass in 0..MAX_FAMILY_PASSES {
        if pass > 0 {
            let settled: HashMap<&str, &[Stroke]> =
                book.entries[base.entries..].iter().map(|e| (e.word.as_str(), e.outline.as_slice())).collect();
            let hold = |o: &[Stroke]| (render_outline(o), candidate_cost(o));
            let roots: HashMap<String, Hold> = families
                .links
                .keys()
                .filter_map(|w| crate::family::chain(families.links, w))
                .filter_map(|(root, _)| settled.get(root).map(|o| (root.to_owned(), hold(o))))
                .collect();
            // A member past the exempt ranks does not inherit a root's dropped onset sound through
            // an irregular form or a prefix (`give` `EUF` is exempt, `gave` is not): the faithful
            // rule applies to those shapes. A regular ending's shape is the root's outline plus
            // the ending's keys, whatever the root's outline is (`think` `-Ŋ`, `thinks` `-ŊZ`).
            let next = family_offers(families, &book.entries, |word, shape, regular| {
                regular
                    || rank_of.get(word).is_none_or(|&r| r < setup.rules.faithful_exempt_rank())
                    || setup.pron.get(word).is_none_or(|prons| setup.rules.faithful_any(shape, word, prons))
            });
            if holds.last {
                break;
            }
            if (next == offers && roots == holds.roots) || pass + 1 == MAX_FAMILY_PASSES {
                holds.last = true;
                holds.locked = settled
                    .iter()
                    .filter(|(w, _)| rank_of.get(*w).is_some_and(|&r| r < LOCK_TOP))
                    .map(|(w, o)| ((*w).to_owned(), hold(o)))
                    .collect();
            }
            holds.roots = roots;
            holds.texts = holds.roots.values().chain(holds.locked.values()).map(|(text, _)| text.clone()).collect();
            offers = next;
            book.reset(&base);
        }
        let open = open_words(pools, &offers, &holds, book);
        contested = place(pools, open, book, &core);
    }
    let released = release(pools, base.entries, book);
    unstrand(pools, base.entries, book, &released, families.links);
    Settled { offers, contested, released }
}

/// For every linked family member, every [`crate::family::shapes`] of its root's settled outline
/// with its endings' keys (`build` `PWHR`: `builds` `PWHR-Z`, `building` `PWHR-G`), and for every
/// prefixed word its prefix's stroke then its stem's outline (`rebuild` `RE/+PWHR`), each kept
/// only if `keep(word, shape, regular)` says so (`regular`: a shape of regular endings only, see
/// [`crate::family::regular_chain`]). `entries` must hold every settled primary.
fn family_offers(
    families: &Families,
    entries: &[Entry],
    keep: impl Fn(&str, &[Stroke], bool) -> bool,
) -> HashMap<String, Vec<Vec<Stroke>>> {
    let mut primary: HashMap<&str, &[Stroke]> =
        entries.iter().filter(|e| e.origin != Origin::Suffix).map(|e| (e.word.as_str(), e.outline.as_slice())).collect();
    // A memorized or preferred word's own outline is its outline, whatever else it settled on.
    for (word, e) in super::fixed_primaries(entries) {
        primary.insert(word, e.outline.as_slice());
    }
    let mut out: HashMap<String, Vec<Vec<Stroke>>> = HashMap::new();
    for word in families.links.keys() {
        let Some((root, keys)) = crate::family::chain(families.links, word) else { continue };
        let Some(root_outline) = primary.get(root) else { continue };
        let regular = crate::family::regular_chain(families.links, word);
        let mut shapes = crate::family::shapes(root_outline, keys);
        shapes.retain(|shape| typable(shape) && !uses_suffix_chord(shape) && keep(word, shape, regular));
        if !shapes.is_empty() {
            out.insert(word.clone(), shapes);
        }
    }
    for (word, link) in families.prefixes {
        let Some(stem) = primary.get(link.stem.as_str()) else { continue };
        if let Some(outline) =
            crate::family::prefixed(link, stem, &primary).filter(|o| typable(o) && !uses_suffix_chord(o) && keep(word, o, false))
        {
            out.entry(word.clone()).or_default().push(outline);
        }
    }
    out
}

/// A word still to settle: its candidates that are still possible, cheapest first (ties by
/// text), each with its text.
struct Open<'a> {
    word: &'a str,
    options: Vec<(String, Candidate)>,
}

/// Every word's live candidates for this pass: its own and its family offers (counted
/// `FAMILY_DISCOUNT` cheaper), minus every text already taken or held for someone else, one per
/// text. A word with none left is unresolved.
fn open_words<'a>(pools: &Pools<'a>, offers: &HashMap<String, Vec<Vec<Stroke>>>, holds: &Holds, book: &mut Book) -> Vec<Open<'a>> {
    let mut open = Vec::with_capacity(pools.words.len());
    for (i, (word, candidates)) in pools.iter().enumerate() {
        // A *pr-* word's family shape outbids its own `pr` outline by the usual two keys
        let discount = if pools.pr[i] { super::PR_DISCOUNT + FAMILY_DISCOUNT } else { FAMILY_DISCOUNT };
        let family = offers.get(word).filter(|_| !pools.no_prose[i]).into_iter().flatten().map(|outline| {
            let candidate =
                Candidate { outline: outline.clone(), origin: Origin::Family, cost: candidate_cost(outline).saturating_sub(discount), split: None };
            (render_outline(outline), candidate)
        });
        let own = pools.texts[i].iter().cloned().zip(candidates.iter().cloned());
        // A locked word keeps exactly its settled outline; a root keeps its first-pass outline but
        // may still move to something strictly cheaper. Neither may take another's held text.
        let exact = holds.locked.contains_key(word);
        let pinned = holds.locked.get(word).or_else(|| holds.roots.get(word));
        let late = !holds.last && pools.ranks[i] >= SKELETON_LATE_RANK;
        let mut options: Vec<(String, Candidate)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for (text, candidate) in own.chain(family) {
            if late && candidate.origin == Origin::Short(Step::Skeleton) {
                continue;
            }
            let barred = match pinned {
                Some((held, cost)) => *held != text && (exact || candidate.cost >= *cost || holds.texts.contains(&text)),
                None => holds.texts.contains(&text),
            };
            if barred || book.taken.contains_key(&text) {
                continue;
            }
            match at.get(&text) {
                Some(&j) if options[j].1.cost <= candidate.cost => {}
                Some(&j) => options[j].1 = candidate,
                None => {
                    at.insert(text.clone(), options.len());
                    options.push((text, candidate));
                }
            }
        }
        if options.is_empty() {
            book.unresolved.push(word.to_owned());
            continue;
        }
        options.sort_by(|(ta, a), (tb, b)| a.cost.cmp(&b.cost).then_with(|| ta.cmp(tb)));
        open.push(Open { word, options });
    }
    open
}

/// Settles every open word into `book`: peeling, then the solver per component. Returns how many
/// words the solver had to arbitrate.
fn place(pools: &Pools, open: Vec<Open>, book: &mut Book, core: &HashSet<&str>) -> usize {
    let weight_of: HashMap<&str, u64> = pools.words.iter().copied().zip(pools.weights.iter().copied()).collect();
    let graph = Graph::new(&open);
    let settled = graph.peel();
    let mut components = graph.components(&settled);
    let contested = components.iter().flatten().filter(|&&w| core.contains(open[w].word)).count();

    let mut open: Vec<Option<Open>> = open.into_iter().map(Some).collect();
    for (slot, _) in open.iter_mut().zip(&settled).filter(|(_, settled)| **settled) {
        let Open { word, mut options } = slot.take().expect("each word is settled once");
        let (text, candidate) = options.swap_remove(0);
        book.place(word, candidate.outline, candidate.origin, text);
    }
    let word_of = |w: usize| open[w].as_ref().map(|o| o.word);
    for component in &mut components {
        component.sort_unstable_by_key(|&w| word_of(w));
    }
    components.sort_unstable_by_key(|c| word_of(c[0]));

    // Every component's words with their edges (frequency weight times cost) and what leaving each
    // out would cost, solved on every core and placed back in component order, so the result is
    // the same however the work was split.
    let problems: Vec<Problem> = components.into_iter().map(|component| problem(&weight_of, &component, &mut open)).collect();
    let assignments = solve_in_parallel(&problems);
    for ((words, _), assignment) in problems.into_iter().zip(assignments) {
        for (word, candidates) in words {
            // Missing only when one component has more mutually exclusive words than texts, even
            // after the solver's own "leave out whoever loses least" fallback: unresolved.
            let Some(&index) = assignment.get(word) else {
                book.unresolved.push(word.to_owned());
                continue;
            };
            let candidate = candidates.into_iter().nth(index).expect("a valid candidate index").0;
            let text = render_outline(&candidate.outline);
            book.place(word, candidate.outline, candidate.origin, text);
        }
    }
    contested
}

/// The open words' options as dense text ids, and which words hold each text.
struct Graph {
    lists: Vec<Vec<u32>>,
    holders: Vec<Vec<u32>>,
}

impl Graph {
    fn new(open: &[Open]) -> Self {
        let mut ids: HashMap<&str, u32> = HashMap::new();
        let lists: Vec<Vec<u32>> = open
            .iter()
            .map(|o| {
                o.options
                    .iter()
                    .map(|(text, _)| {
                        let next = dense(ids.len());
                        *ids.entry(text.as_str()).or_insert(next)
                    })
                    .collect()
            })
            .collect();
        let mut holders: Vec<Vec<u32>> = vec![Vec::new(); ids.len()];
        for (w, list) in lists.iter().enumerate() {
            for &t in list {
                holders[t as usize].push(dense(w));
            }
        }
        Self { lists, holders }
    }

    /// Which words peeling settles: one whose cheapest text no other unsettled word holds, until
    /// none is left. Settling a word only lowers how many words hold each of its texts, so a
    /// worklist over those counts reaches the same fixed point as rounds would.
    fn peel(&self) -> Vec<bool> {
        let mut count: Vec<u32> = self.holders.iter().map(|h| dense(h.len())).collect();
        let mut settled = vec![false; self.lists.len()];
        let mut queue: Vec<usize> = (0..self.lists.len()).filter(|&w| count[self.lists[w][0] as usize] == 1).collect();
        while let Some(w) = queue.pop() {
            if settled[w] {
                continue;
            }
            settled[w] = true;
            for &t in &self.lists[w] {
                count[t as usize] -= 1;
                if count[t as usize] == 1
                    && let Some(&other) = self.holders[t as usize].iter().find(|&&o| !settled[o as usize])
                    && self.lists[other as usize][0] == t
                {
                    queue.push(other as usize);
                }
            }
        }
        settled
    }

    /// The unsettled words, grouped into components linked by shared texts.
    fn components(&self, settled: &[bool]) -> Vec<Vec<usize>> {
        let mut sets = UnionFind::new(self.lists.len());
        for holders in &self.holders {
            let mut live = holders.iter().map(|&w| w as usize).filter(|&w| !settled[w]);
            if let Some(first) = live.next() {
                for other in live {
                    sets.union(first, other);
                }
            }
        }
        let mut components: HashMap<usize, Vec<usize>> = HashMap::new();
        for w in (0..self.lists.len()).filter(|&w| !settled[w]) {
            components.entry(sets.find(w)).or_default().push(w);
        }
        components.into_values().collect()
    }
}

/// `n` as a dense `u32` id: there are far fewer words and texts than 2^32.
fn dense(n: usize) -> u32 {
    u32::try_from(n).expect("fewer than 2^32 words and texts")
}

/// Disjoint sets over `0..n`, with path halving.
struct UnionFind(Vec<usize>);

impl UnionFind {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}

/// One component's words taken out of `open`, as a solver problem.
fn problem<'a>(weight_of: &HashMap<&str, u64>, component: &[usize], open: &mut [Option<Open<'a>>]) -> Problem<'a> {
    let mut no_match = Vec::with_capacity(component.len());
    let words = component
        .iter()
        .map(|&w| {
            let o = open[w].take().expect("each word is in one component");
            // The settling weight (`Pools::weights`): the word's count, at least once said so a word the
            // frequency list has never seen still counts for a stroke, divided down for a memorized word.
            let weight = weight_of.get(o.word).copied().unwrap_or(1).max(1);
            let candidates: Vec<Candidate> = o.options.into_iter().map(|(_, c)| c).collect();
            no_match.push(no_match_cost(o.word, weight, &candidates));
            let edges = candidates
                .into_iter()
                .map(|c| {
                    let edge = weight * u64::from(c.cost);
                    (c, edge)
                })
                .collect();
            (o.word, edges)
        })
        .collect();
    (words, no_match)
}

/// One component for the solver: each word with its candidates and their edge costs, and what
/// leaving each word out would cost.
type Problem<'a> = (Vec<(&'a str, Vec<(Candidate, u64)>)>, Vec<u64>);

/// Every problem solved on every core, answers in `problems` order. The biggest components go to
/// whichever thread is free next, so one large component doesn't hold up a whole chunk.
fn solve_in_parallel<'a>(problems: &[Problem<'a>]) -> Vec<HashMap<&'a str, usize>> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let mut order: Vec<usize> = (0..problems.len()).collect();
    order.sort_unstable_by_key(|&i| std::cmp::Reverse(problems[i].0.len()));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut answers: Vec<Option<HashMap<&str, usize>>> = vec![None; problems.len()];
    let solved: Vec<(usize, HashMap<&str, usize>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&i) = order.get(k) else { break };
                        let (words, no_match) = &problems[i];
                        done.push((i, solve_contested(words, no_match)));
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("a solver thread panicked")).collect()
    });
    for (i, answer) in solved {
        answers[i] = Some(answer);
    }
    answers.into_iter().map(|a| a.expect("every problem is solved")).collect()
}

/// A rare word settled on a stroke a far commoner word keeps for its extras (`Pools::barred`)
/// gives it up: it moves to its cheapest candidate that is free and not kept either, or, with
/// none, has no primary and is written by its backups. Words are taken in frequency order, so a
/// stroke one frees is there for the next.
fn release(pools: &Pools, base: usize, book: &mut Book) -> HashSet<String> {
    let mut released: HashSet<String> = HashSet::new();
    let index: HashMap<&str, usize> =
        book.entries.iter().enumerate().skip(base).map(|(i, entry)| (entry.word.as_str(), i)).collect();
    let mut gone: HashSet<usize> = HashSet::new();
    let moves: Vec<(usize, usize)> =
        pools.iter().enumerate().filter_map(|(p, (word, _))| index.get(word).map(|&i| (p, i))).collect();
    for (p, i) in moves {
        let text = render_outline(&book.entries[i].outline);
        // A memorized word bids at a fraction of its weight, so it looks rare here; its family
        // shape is still its own, never a commoner word's extra (`feels`, memorized `FĒLS`, keeps
        // its family's `FĒLZ`, which `feelings` would otherwise keep as an extra).
        let own_shape = book.entries[i].origin == Origin::Family && pools.memorized[p];
        if !pools.barred(p, &text) || own_shape {
            continue;
        }
        book.taken.remove(&text);
        released.insert(text.clone());
        let word = book.entries[i].word.clone();
        let better = pools.candidates[p]
            .iter()
            .zip(&pools.texts[p])
            .filter(|(_, text)| !book.taken.contains_key(*text) && !released.contains(*text) && !pools.barred(p, text))
            .min_by(|(a, ta), (b, tb)| a.cost.cmp(&b.cost).then_with(|| ta.cmp(tb)));
        if let Some((better, text)) = better {
            book.taken.insert(text.clone(), word);
            book.entries[i].outline.clone_from(&better.outline);
            book.entries[i].origin = better.origin;
        } else {
            gone.insert(i);
            book.unresolved.push(word);
        }
    }
    if !gone.is_empty() {
        let mut at = 0;
        book.entries.retain(|_| {
            at += 1;
            !gone.contains(&(at - 1))
        });
    }
    released
}

/// A word whose primary costs more than one of its own candidates nobody holds moves to the
/// cheapest such candidate. The last pass reserves every locked word's and root's text for its
/// owner even when the owner then moves to something cheaper, which can leave that text free but
/// unreachable (*spectre* on `SPEBGT/+*R` with `SPEBGT/+-R` free). Moving to an unclaimed text
/// costs nobody anything; in frequency order, so a text one move frees is there for the next. A
/// stroke a rare word just gave up (`released`) is the common word's, not free.
fn unstrand(pools: &Pools, base: usize, book: &mut Book, released: &HashSet<String>, links: &HashMap<String, Link>) {
    let index: HashMap<&str, usize> =
        book.entries.iter().enumerate().skip(base).map(|(i, entry)| (entry.word.as_str(), i)).collect();
    let moves: Vec<(usize, usize)> =
        pools.iter().enumerate().filter_map(|(p, (word, _))| index.get(word).map(|&i| (p, i))).collect();
    for (p, i) in moves {
        // A regular family member's shape counts at the discount it settled with, so a raw-cheaper
        // candidate of its own (Plover's `TKRUGS` for `drugs`, a lighter pinky than its family's
        // `TKRUG` + `-Z`) doesn't undo it. An irregular form (`held`) still moves to its own cheaper reading.
        let entry = &book.entries[i];
        let regular = entry.origin == Origin::Family && links.contains_key(&entry.word) && crate::family::regular_chain(links, &entry.word);
        // A `pr` outline counts at its discount too, so the word keeps its one shape.
        let discount = match (regular, pools.pr[p]) {
            (true, true) => super::PR_DISCOUNT + FAMILY_DISCOUNT,
            (true, false) => FAMILY_DISCOUNT,
            _ if entry.origin == Origin::Short(Step::Pr) => super::PR_DISCOUNT,
            _ => 0,
        };
        let current = candidate_cost(&book.entries[i].outline).saturating_sub(discount);
        let better = pools.candidates[p]
            .iter()
            .zip(&pools.texts[p])
            .filter(|(c, text)| c.cost < current && !book.taken.contains_key(*text) && !released.contains(*text) && !pools.barred(p, text))
            .min_by(|(a, ta), (b, tb)| a.cost.cmp(&b.cost).then_with(|| ta.cmp(tb)));
        if let Some((better, text)) = better {
            let word = book.entries[i].word.clone();
            book.taken.remove(&render_outline(&book.entries[i].outline));
            book.taken.insert(text.clone(), word);
            book.entries[i].outline.clone_from(&better.outline);
            book.entries[i].origin = better.origin;
        }
    }
}
