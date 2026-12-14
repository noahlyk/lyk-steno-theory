# Decisions

[← back to the table of contents](README.md) · [← back to the main README](../README.md)

This is not a learner's chapter — it's a maintainer's log. The chapters in the table of contents
explain how the theory works *now*; this explains why a run of real decisions this session landed
the way they did, so nobody (human or AI) reverts one by accident without knowing it was
deliberate. Each entry: what changed, the concrete problem that forced it, and what regresses if
undone. In commit order.

**Join key renamed `^` → `+` (`38f11c8`).** Pure notation, no behavior change — `^` collided
visually with nothing in particular, `+` reads better next to Plover's own `*`. If this gets
reverted on its own, every doc, every `rules/*.toml` entry, and the plugin template's own parser
all have to move together or the dictionary and the deployed plugin disagree on notation.

**Backup entries: a shorter word's own outline, plus whatever's left over (`f8687f2`, later
rewritten by `ada24ff`).** `build` → `PWEULD`, `building` → the unrelated-looking fused `PWEULGD`,
because every word's outline was derived from its own pronunciation alone — nothing ever checked
"is there already a shorter placed word to build this one from instead." Fixed with a second,
additive pass: for every word, try every split of its own sounds against three composition kinds
(a trailing reduced syllable as a suffix continuation, a leading consonant cluster folded onto a
placed word's first stroke, two whole placed words back to back), and add every safe match as an
extra entry — `build`'s `PWEULD` plus `+-G` also reaches `building`, without touching `building`'s
own primary outline at all. Runs to a fixed point so a backup can chain through another backup:
`green`+`house`→`greenhouse`, then `greenhouse`+`+-Z`→`greenhouses`, with neither needing its own
primary outline to look like that. See [syllables & folding](syllables.md) for the full mechanism.
**Never revert this to "first match wins"** — the whole point of trying every split and running to
a fixed point was that the first-match version missed chained compounds and left real words
(`buildings`) without a sane way in. Deliberately *not* extended to two-syllable suffixes (`-ism`,
`-ity`, `-ary`, `-ical`, `-logy`, `-cy`, `-ify`) — the real derivation needs a consonant-migration
pattern (how the stem's own ending consonant shifts before the suffix lands) too irregular to
guess safely without real design work, not just effort. Don't paper over that gap with a guess.

**One-stroke-per-word, stated as policy (`12927ec`).** A word gets *exactly one* single-stroke
outline — no `NOT`/`OT`/`PHOT`-style competition for the same word — but unlimited `+`-joined
multi-stroke backups, judged on predictability (does it decompose into pieces a learner already
knows) rather than brevity. This was always true of the single-stroke machinery by construction;
what changed is making it an explicit, written invariant so a future change doesn't casually add a
second single-stroke way to reach a word and call it a feature. If you're ever tempted to add an
alternate single-stroke spelling for a word "because it's reasonable too" — don't; that's the
`NOT`/`OT`/`PHOT` problem by definition.

**The `cat`/`captain` fragment bug (`57d99d7`).** `cat` was losing its own natural `KAT` to
`captain` — a word that's actually *less* frequent in the corpus's own ranking here, but got
there first because `matches_real_consonants`/`drop_fragments` only checked a word's first and
last syllable when deciding whether a sound counted as a "fragment" to drop. `cat`'s own `K-A-T`
happened to overlap bit-for-bit with a coda cluster from an *earlier* syllable of `captain` that
gets dropped entirely, so the fragment check falsely flagged `cat`'s legitimate, complete sound as
someone else's leftover. Fixed by checking a syllable's own full structure, not just the
word's endpoints. If this regresses, it won't look like "captain changed" — it'll look like some
unrelated short, common word losing its natural outline to a longer word that merely happens to
contain its sounds as a sub-fragment. Watch for that shape of bug, not just this one instance.

**Shrimple-style spelling mode (`5f1dd71`).** Some words (`stenography`) have no CMUdict
pronunciation at all, so the rules engine has nothing to generate a stroke from — the phonetic
fallback used to garble these since it only knows how to read keys back as *sounds*, not letters.
Added a second marker bit (`~`, alongside the join key's `+`) that switches a run into letter-exact
spelling: each stroke after the marker reads back as one literal letter from `rules/spelling.toml`,
not a guessed sound. This reuses the join key's own "whole run handed to the plugin at once"
mechanism — no new keymux engine state needed. See [spelling mode](spelling-mode.md).

**Suffix VIP fallback (`ff01ea4`).** A suffix stroke (`+-D`, `+-G`, …) only read as its real
suffix text when some specific *combined* outline happened to already be a literal dictionary
entry — struck after a stem with no matching entry, it read as a bare, vowelless consonant guess
instead (`+-D` → `"d"`, not `"ed"`). This defeated the entire point of giving suffixes their own
reserved strokes in the first place: a suffix is supposed to be struck-and-trust, unconditionally,
the same way reserved commands and punctuation are. Fixed by having the phonetic fallback
(`Rules::resolve`, mirrored in the generated plugin) check `rules/suffixes.toml`'s own chords
*first*, for any stroke after the first that carries the join key, before ever falling through to
a generic phonetic guess. **This must stay unconditional.** Reintroducing any "only if it's a known
combination" gate here reopens the exact bug — a suffix silently working sometimes and not others
depending on what it's attached to, which is the single complaint this fix exists to kill.

**Continuation stem reads its real word, not raw phonemes (`f44bfe2`).** Even with the suffix fix
above, a continuation run whose *stem* (the first stroke) wasn't backed by a literal combined
dictionary entry still got re-derived from scratch as raw phonemes — including stems that are
themselves perfectly good, already-placed words. `SKP` is "and"'s own brief; nothing about
`S-K-P` spells "and" phonetically, so `SKP`+`+-R` read back as `"sper"` (`SKP` decoded as raw
onset consonants, with "-er" correctly appended to the wrong base entirely). Fixed by having
`resolve` check an already-placed single-stroke word first for the *first* stroke of an unmatched
run, using its real text instead of re-guessing: `SKP/+-R` now reads `"ander"`, `PWHR/+-D` reads
`"builded"` instead of `"mred"`. Scoped to a single-stroke stem for now — a multi-stroke placed
word as a run's own stem is a known, not-yet-covered extension, not a decision to leave it out
forever. See [the fallback](fallback.md) for the exact mechanics.

**keymux's own plugin-fallback layout bug (keymux commit `5a4460f`, sibling repo).** Found while
chasing a live report that `+` sometimes "made a separate word." Root cause lived in keymux, not
lyk: `Chain::lookup` rendered the stroke window it hands a plugin's fallback export using a
hardcoded default 23-key Plover layout, not the `Layout` the chain was actually built with. Any
extra key a theory defines — lyk's `+`, or any other theory's own join/spelling/whatever key — has
no name in that default layout, so the free-standing `render_strokes` call silently dropped it
before the plugin ever saw it: the plugin had no way to tell a continuation stroke from a fresh one
once dictionary lookup missed, because the one bit that said so was already gone from the text by
the time it got there. Fixed by having `Chain` keep the `Layout` it loaded with and render with
that instead of the hardcoded default. **This fix is generic, not a lyk accommodation** — it
affects any theory with any extra key, which was the explicit condition on making it at all (see
[the join key](join-key.md)'s closing note). It landed on a detached HEAD in the keymux repo and
still needs to be placed on a real branch — if that commit gets lost, every theory with a custom
extra key (not just lyk) silently regresses to this exact bug the moment its dictionary misses.

**CLI default corpus size matched to what's actually deployed (`1f26529`).** `quote`, `resolve`,
`lookup`, and the standalone `plugin` command all defaulted to a smaller word count (20k-30k) than
`build`/`deploy`'s 100k. A mid-frequency word only earns its full brevity treatment once the
generator has placed enough higher-ranked words to know what's still free, so a smaller ad-hoc
build can show a strictly worse outline than what's actually shipped — confirmed concretely with
`quitters`: a 2-stroke backup composition at the old 30k default, a clean 1-stroke `KWEURTZ`
(matching Lapwing's own stroke count) at the real 100k the deployed dictionary uses. Not an engine
bug — a diagnostic tool quietly demonstrating a weaker, un-shipped build of itself. Fixed by
matching every CLI default to 100k. **If these defaults drift apart again, every stand-alone
`quote`/`resolve`/`lookup` run becomes a false demo of lyk's own quality**, understating exactly
the terseness comparisons the whole project is judged by.

**The "stranded outline" investigation turned out smaller than it looked (`ae725e4`).** `take`
sitting on a starred `TA*EUBG` while the plain `TAEUBG` sat unclaimed was the motivating report -
and it was a false alarm. `TA*EUBG` isn't `take`'s own primary at all: it's a `Backup` entry
(`T` + the rare word `ake`'s own starred outline, itself a genuine, permanent collision against
`make`), and `generate::cheapest` already correctly picks `take`'s real primary, the clean 5-key
brief `TAEBG` - the confusion was entirely the next entry's bug (`lookup`/`explain` showing the
wrong thing). A real, much smaller issue *did* turn up while checking: ten words (`wow`, `honest`,
`bottle`, `public`, `hiding`, `gasps`, `flowers`, `grunting`, `honey`, `bloody`) sit on a brief
that costs more than their own plain-rules reading, which is sitting completely free. An automatic
fix was tried - first a blanket "use whichever is cheaper," then a narrower version that only
strips a candidate's own gratuitous star - and **both were reverted**. The blanket version
relitigated briefs as foundational as `a`'s own `AEU` against an unrelated pronunciation's shorter
reading; even the narrow, star-only version rippled into several hundred other words' outlines,
some worse off, because this generator settles every word once, commonest-first, with nothing
revisited - changing even one early word reshuffles everything after it. That ripple is an
accepted cost for a human adding a `[word]` override, not for code deciding on its own. What
shipped instead: a standing count, printed by `build` as "words stranded on a worse outline than
their own, unclaimed plain reading," surfacing exactly these ten for a maintainer to fix by hand
with `[word]` the normal way. **Don't revive the automatic version** without first finding a
comparison that can't reach past the specific word it's meant to help - "cheaper" alone isn't it.

**`lookup`/`explain` now read the real dictionary (`62a2dae`).** Both called the raw phonetic
candidate computation directly (`setup.candidates(...)`), bypassing `generate()`'s full collision
resolution, briefs, and backup entries entirely, and never marking continuation strokes with the
join key either - `lookup quitters` showed a garbled, unjoined `KWEUT/-RZ` even though the real,
deployed dictionary has the clean, single-stroke `KWEURTZ`. This is also what made the `take`
investigation above take as long as it did: the tool being used to check the generator's output
was itself the thing lying. Fixed by routing `lookup`'s word/phrase path through
`generate::generate` + `generate::cheapest`, same as `quote`/`resolve` already do, falling back to
the raw candidate only for a word that never made it into the generated dictionary at all.
`explain` keeps its existing `ours` line exactly as it was on purpose - it's a deliberately
rules-only view, for seeing how the theory derives a word step by step - and gains a new `deployed`
line next to it showing the real answer, rather than conflating the two. **If `ours` and
`deployed` ever get merged back into one line, this exact confusion comes back**: a rules-only
derivation is not the same question as "what does this word actually stroke as," and both answers
are worth keeping visible, not just one.

**Spelling mode gained an encoder (`b6e1107`, `36efc64`).** It could only ever decode: `resolve`
read a hand-written `~`/`+` letter-chord outline back into a word, but nothing went the other way
- a word with no pronunciation at all (`stenography`, not in CMUdict) had to be spelled out by
hand, letter by letter, against `rules/spelling.toml`, by eye, before `resolve` could even confirm
it. `Rules::spell_word` is `resolve_spelling`'s exact inverse: given the word, it produces that
outline directly. Wired into `quote`'s fallback chain, then into `lookup`'s `reverse_word` and
`explain`'s no-pronunciation branch once the concurrent `lookup`/`explain` accuracy fix above
landed and touched exactly those two functions - deliberately sequenced to avoid editing the same
code at the same time as that fix. **Does not need porting to keymux**: keymux only ever decodes
strokes someone actually presses (already true for spelling mode, via the generated plugin's
letter table), it never needs to compute what to press for a word - that's purely a lyk-side
authoring/lookup concern.

**Contractions backfilled into the frequency rank (`CONTRACTIONS` in `src/analysis.rs`).** Every
contraction was silently invisible to the whole generator, no matter how common - `don't` has a
real CMUdict pronunciation but was missing from the generated dictionary entirely, so striking its
own, correct outline fell through to the raw phonetic-miss fallback and garbled it. Root cause: the
frequency corpus strips every apostrophe (`don't` is counted there as `dont`), while CMUdict keeps
the real spelling, and the generator's word list is built from the *intersection* of a rank and a
pronunciation - `dont` has no pronunciation, `don't` has no rank, so neither spelling was ever both
at once. Fixed with a hand-curated table (69 entries, verified against both files) backfilling each
real contraction's rank from its stripped form's. **Deliberately hand-curated, not derived by
stripping every apostrophe CMUdict has**: most of those are unrelated possessive-noun pronunciation
entries (`thing's`) that would otherwise wrongly borrow their plural twin's rank (`things`) - this
table is closed-class English contractions only. A few (`he'll`/`hell`, `we'll`/`well`,
`who're`/`whore`) share their stripped spelling with a real, unrelated word already at that rank;
the contraction borrows an approximate rank from it rather than its own true frequency - an
accepted, minor imprecision, not a reason to revert this. **If this table shrinks or disappears,
every contraction in it goes back to being untypeable as itself**, not just briefed differently.

**`make` = `AEUBG`, dropping its own `M`, is not a bug (investigated, confirmed intentional).** One
of Plover's own gold dictionary entries writes "make" with a bare `P` instead of the real `M` chord
`PH`; `best_brief`/`drop_fragments` (`src/generate.rs`, `src/rules.rs`) correctly flags holding only
*half* of `M`'s real chord as disallowed and "repairs" it by deleting the fragment entirely, same as
it does for **113 other words**, including some of the most common in English (`the`→`-T`,
`not`→`OT`, `that`→`A`, `for`→`-R`, `never`→`EFR`). Confirmed from the code's own doc comments this
is the sanctioned, intended behavior, not a failure mode: "a brief is always free to leave out a
whole sound it isn't attempting to represent." **Do not change this shared heuristic to disallow a
full onset/coda drop** - it would silently reshuffle over a hundred already-memorized, currently-
correct briefs for the most common words in the language. A specific word that still bothers a
learner (`make`, say) gets a one-off `[word]` override in `rules/briefs.toml`, the normal path for
"someone looked at this one and decided differently" - zero blast radius on the other 112.

**A real test suite: a hardcoded quote corpus, and structural QA guards.** Every check of "is lyk
actually terser" so far was a human running `quote` by hand and eyeballing a table - no regression
test ever failed if a rule change quietly made the theory worse. `src/quote_corpus.rs` hardcodes
~100 passages (public-domain lines plus plain, unremarkable prose written for the file - deliberately
*not* a curated set that would flatter lyk, since that would measure the curation, not the theory)
and scores every one exactly the way the live `quote` command does (`quote::rows_for`/`quote::cost`,
shared code, not a reimplementation), then asserts against thresholds set just under a real, actual
run: 103 passages, lyk beat Plover outright on 60 (58.3%) and Lapwing on 76 (73.8%); of 1,216 words,
lyk cost fewer keys than Plover on 18.2% and Lapwing on 33.0% (and cost *more* on only 9.5% / 5.2%);
aggregate keys across the whole corpus: lyk 4,640, Plover 4,694, Lapwing 5,039 (lyk is 1.2% cheaper
than Plover, 7.9% cheaper than Lapwing, in aggregate). Thresholds were set a few points under these
numbers - deliberately harsh, not a loose sanity floor: a real regression should fail this
immediately, and a real improvement should raise the constants back up in the same commit, not
leave them stranded low. `src/quality.rs` adds structural QA guards unrelated to terseness - no two
words ever sharing a stroke, every sufficiently common pronounceable word actually having an
outline (the exact kind of check that would have caught the `don't` bug the day it shipped, instead
of a live user hitting it), the stranded-word count not silently growing past its known baseline
(0, as of the entry below - it was 10 when this test was first written), and no generated word
colliding with a reserved command/punctuation/fingerspelling stroke. Both share one production-scale
dictionary build (`src/dictionary_fixture.rs`, a `LazyLock`) rather than paying the few-second
`generate()` cost per test - the whole suite (32 tests) runs in ~5 seconds. **If this corpus or
these thresholds get deleted "to make CI faster," every regression this session fixed by hand (and
ones nobody's found yet) can silently come back with nothing to catch them.**

**Six top-100 words were paying for a fragment-safety rule they didn't need to (`rules/briefs.toml`:
`on`, `from`, `no`, `then`, `day`, plus `bloody`/`wow`/`bottle`/`honest`/`flowers`/`gasps`/
`grunting`/`hiding`/`honey`/`public` from the stranded-word list, and `make` below).** The
quote-corpus benchmark surfaced these as real, measured losses, not guesses. Root cause for the
first five: Plover often writes an extremely common monosyllable using only half of this theory's
own multi-key onset/coda chord (`on`'s Plover brief `OB` is missing the `P` of coda "N"'s real
`-PB`; `from`'s `PR` is missing the `T` of onset "FR"'s real `TPR`; same pattern for `no`, `then`,
`day`) - a deliberate professional shorthand, but one `matches_real_consonants` always rejects,
since it cannot tell "a brief someone meant" from "a fragment that got there by accident" (the exact
same mechanism investigated for `make` below). Each was checked by hand - confirmed free
(`cargo run -- resolve -- <outline>`), confirmed nowhere else in `rules/briefs.toml` already -
before pinning as a literal override. **`one` was checked the same way and deliberately left alone**:
its own shortest Plover candidate (`WUB`) hits this identical rejection, but `one = "WUPB"` already
exists as a separate, older, deliberate decision (a homophone fight with `won`) documented in
`rules/briefs.toml` itself - not an oversight to pile a second fix onto.

**Two contractions (`they're`, `shouldn't`) still cost more than Plover's own brief even after the
rank-backfill fix above - fixed; seven others (`can't`, `didn't`, `hadn't`, `we've`, `hasn't`,
`haven't`, `wasn't`) checked and deliberately left alone.** All nine were visible to the generator
only because of the `CONTRACTIONS` backfill, but several still land far outside `briefs.toml`'s own
1,500-word window even with a backfilled rank, so `best_brief` never tries Plover's candidate for
them at all unless named explicitly. `they're` (saves 3 keys: a free `THER`, vs. a three-homophone
collision fallback `THA*EUR`) and `shouldn't` (saves 3 keys and a stroke-count tie broken on keys:
`SH-PBT` vs. `SH*UPBTD`) both clear this file's own stated bar for naming a word past the window
(**"saves at least three whole keys… that outline's first and last consonants are a whole cluster…
and claiming it does not take a stroke a commoner word already has"** - see the "past this point"
section) and were added. The other seven save only 1-2 keys each - below that same stated bar - so
per this file's own already-documented policy they were left alone, not force-included. **If someone
"fixes" those seven anyway, they are relitigating an existing, written threshold, not filling a
gap** - raise that, don't just add the entries.

**All ten words `build`'s "stranded on a worse outline" count ever flagged are now fixed
(`rules/briefs.toml`); the count is 0 and `src/quality.rs`'s baseline was lowered to match.** Every
one followed the exact same shape: the word's own plain-rules reading was strictly cheaper (fewer
strokes, or the same strokes with fewer keys) than its deployed outline, and that cheaper reading
was confirmed completely free before pinning it. Three distinct root causes among the ten, worth
knowing so the next one is diagnosed faster instead of re-investigated from scratch: (1) a star
nobody needed (`wow`, `bottle`, `flowers` - Plover's own candidate happened to carry a star for a
reason specific to Plover's theory, not a real collision here); (2) a word split across two strokes
when the rules' own single-stroke fold fits fine (`gasps`, `grunting`, `hiding` - all now one
stroke, matching Lapwing); (3) an onset sound that was never actually attempted getting struck
anyway (`honest` - the rules' own reading correctly has no "h", since it's silent in this word;
Plover and Lapwing both write an "h" nobody says). `honey` and `public` were smaller, unexplained
key differences, not fitting any of the three patterns above - just confirmed cheaper and free. **If
this count goes above 0 again, something in collision resolution regressed - it is not something to
raise the baseline to tolerate.**

**`make = AEUBG` investigated and fixed - confirmed a genuine defect, not the 113-word pattern it
looked like at first (`rules/briefs.toml`: `make = "PHAEUBG"`).** One of Plover's own gold entries
writes "make" with a bare `P` instead of the real `M` chord `PH`; `matches_real_consonants` correctly
flags the bare `P` as holding only half a real chord, and its "repair" deletes it entirely rather
than completing it, landing on `AEUBG` - a vowel-only outline with zero trace of the word's actual
first sound. The earlier investigation found 113 *other* words relying on this exact same
fragment-drop mechanism deliberately (`the`→`-T`, `not`→`OT`, `never`→`EFR`, and so on) and
correctly concluded the shared heuristic itself must not change. `make` is simply one of the rare
cases on that list where the dropped result lands on something confusing enough (a word with no
trace of its own first sound at all, rather than a short known brief) to be worth a one-off
`[word]` override - exactly the per-word escape hatch that finding already recommended, now applied.
**This does not reopen the question of changing `best_brief`/`drop_fragments` themselves** - that
was a closed, investigated decision; this is just one of the data points it already anticipated
getting hand-fixed individually.

**`which` takes Lapwing's `KH`, not Plover's own (rejected) `WEU` (`rules/briefs.toml`:
`which = "KH"`).** Same fragment-check mechanism as `on`/`from`/`no`/`then`/`day` above - Plover's
own candidate `WEU` for "which" trips `matches_real_consonants` too (lyk's onset table gives a
"wh"-spelled word the full `WH` chord, so bare `W` is only half of it) - but here the user asked
for Lapwing's own, even shorter `KH` specifically, not a repair of Plover's rejected candidate.
`KH` belonged to `charge` (its own Plover brief, rank ~62,700) until this override: `which` is
roughly 300x more common (rank ~200) and simply gets processed first in the rank-ordered pass, so
`charge` falls back automatically to its own next candidate, `KHARPBLG` - its own plain rules
reading, which Lapwing agrees with, not an error or a downgrade worth worrying about. Confirmed
nothing else moved. **If `which`'s override is ever removed, don't "fix" it by pointing it back at
Plover's `WEU`** - that candidate is the one that fails the fragment check in the first place; the
literal `"KH"` is what makes this work.

**A continuation's stem drops its own silent `e` before a vowel-initial suffix
(`Rules::resolve`/`drop_silent_e`, mirrored in `generate_plugin`'s template).** `SR/+-G` ("have"
plus the standalone "-ing" suffix) read back as "haveing" - the stem's real text ("have", found by
the earlier stem-recognition fix) concatenated with the suffix's real text ("ing") with nothing in
between to apply basic English spelling. Confirmed this wasn't an isolated case: `AOUS/+-G` ("use"
plus "-ing") had the exact same problem, reading "useing" instead of "using" - anything with a
silent trailing `e` before a vowel-initial continuation was affected, not just "have". Fixed by
computing the very next piece's text *before* committing the stem, so a trailing silent `e` can
drop when it's genuinely silent (preceded by a consonant) and what follows starts with a vowel -
`entire` + `ly` correctly keeps its `e` (consonant-initial suffix), `agree` + `ing` correctly keeps
it too (the letter before the `e` is already a vowel, so it was never silent). Mirrored into the
generated plugin's own template and verified by compiling that generated source standalone and
calling its `resolve` directly - the two must never drift, since the deployed plugin is what a real
keystroke actually reaches. **Known, accepted gap**: "dye"/"singe" keep their `e` before "-ing" in
real English specifically to stay visually distinct from "die"/"sing" - not special-cased, since
these are rare exceptions to an otherwise reliable general rule, not a sign the rule is wrong.

**`but` = `UT` was the `make`/`AEUBG` bug again, not a real win (`rules/briefs.toml`:
`but = "PWUT"`).** `UT` looked like a genuine terse win over both Plover's `PWU` and Lapwing's
`PWUT` - but checking Plover's real dictionary file directly, there is no single-stroke `UT` entry
for "but" anywhere in it. Its actual entries are `PWU`, `PWUT`, `PWHUT`, `PWUTS`, `PWUTD`, `WUT`,
and a two-stroke `PWUT/UT`. `WUT` uses bare `W` for "but"'s real `/b/` sound (the full chord is
`PW`); the same fragment-safety check that produced `make`'s bug flagged the bare `W` and deleted
it outright, landing on `UT` - a candidate that was never one of Plover's own answers, with zero
trace of the word's actual first sound. Pinned to the correct phonetic reading, `PWUT`, which also
matches Lapwing exactly. Cost the quote-corpus benchmark a small amount of real ground (lyk's
Lapwing win rate 74.8% vs the 1.2%/7.5% aggregate savings thresholds, down slightly from before) -
thresholds lowered to match in the same commit, same as every other real-but-small regression this
session accepted for correctness. **If `but` is ever "optimized" back toward `UT`, it is
reintroducing this exact bug, not finding a real improvement** - check `matches_real_consonants`
for a bare, partial-chord Plover candidate before trusting any single-stroke win that looks too
good, the same lesson `make` already taught once.

**A physical ergonomics model, diagnostic only so far (`src/ergonomics.rs`).** Every cost
comparison in this theory until now was pure key count - two outlines with the same number of keys
were treated as equally good, even though some physical shapes are much harder to execute than
others. Built from the user's own real keyboard diagram (`# +S TK PW HR AO - EU * FR PB LG TS DZ`,
a standard steno layout, not a flat-QWERTY finger chart) and two corrections made mid-design by the
user, both load-bearing: (1) a single finger pressing both its own rows (`TK`="D", `PW`="B") is
*not* a penalty by itself - those are foundational, universal steno chords; the real cost is **row
transitions** walking a hand's active fingers in physical order (`SKPH`, bottom-bottom-top-top, one
transition, fine; `STWH`, bottom-top-bottom-top, three transitions, alternates every finger, bad) -
and (2) the join key is excluded from the pinky-usage tax entirely, since it's a separate physical
key present in nearly every continuation regardless of which words are involved, so taxing it would
penalize "more than one stroke," not any real word choice. The right pinky is a real, structural
asymmetry in the layout itself (it alone owns two columns, `T`/`S` and the further-stretch `D`/`Z`,
where every other finger owns one) - not something any theory choice can fix, only something a cost
model can account for.

Scored the real dictionary: ergonomic cost already correlates with frequency somewhat on its own
(top-1,000 words average 2.05, climbing to ~3.8 past 10,000) - reinforcing a trend already present,
not fighting it. The worst offenders at every frequency band are dominated by `STR`/`SPR` onset
clusters (`street`, `strong`, `straight`, `surprise`), which matches commonly-cited real-world
steno complaints, not a false positive in the model. **Deliberately not wired into `cheapest`,
`best_brief`, or any word's actual outline yet** - this is read-only and diagnostic, guarded by its
own ceiling test (`the_real_dictionary_stays_within_known_ergonomic_ceilings`) so a future rule
change can't silently make the dictionary physically worse to type without the test catching it,
but no outline has been changed on ergonomic grounds alone. The next real step, not yet started: a
one-off `[word]`-override pass on the ~20 top-1,000 words that score worst, the same safe,
individually-verified pattern already used for `make`/`on`/`but`/`which` - not a sweeping change to
the shared cost function. **If this module gets deleted "since it doesn't do anything yet,"** the
next regression it would have caught (a rule change that makes a whole class of words less
comfortable without anyone noticing, since key count alone can't see it) comes back with nothing to
catch it.

**Backup generation now composes two-stroke suffixes too (`Rules::two_stroke_suffix`,
`src/generate.rs`'s new "(a2)" composition).** The single-stroke stem+suffix backup pass
(`Rules::suffix_split`) never covered `-ism`, `-ary`/`-ery`/`-ory`, `-ical`, `-logy`, `-cy`/`-sy`,
`-ify`/`-fy` - a documented, deliberate deferral, since these two-syllable suffixes' own chords in
`rules/suffixes.toml` sometimes migrate a consonant backward onto the *first* stroke in a way plain
syllable rules wouldn't reproduce (`-ism`'s own `+EUZ/+-PL` ends its first stroke in a `z` that
ordinary syllabification would give the second syllable instead). Rather than risk re-deriving that
migration and getting it wrong, the fix finds the match by **spelling** instead of sound - a word
ending in one of these suffixes' own letters (`cubism` ending in "ism") has its stem looked up by
spelling directly (`word_outline.get("cub")`), and the suffix's own chord is reused exactly as
written in `rules/suffixes.toml`, never re-derived. Confirmed against a real production build: 327
new backup entries, including `cubism` → `KUB/+EUZ/+-PL`, `trilogy` → `TRAOEU/+OL/+SKWREU`,
`chemical` → `KEPL/+-BG/+UL`, `quantify` → `KWAPBT/+U/+TPAOEU`, `salary` → `SAL/+-R/+AOE`. These are
backups only - `cheapest()` still picks whatever's actually shortest for a word's primary entry, so
a word that already had a cheaper single-stroke fold from an unrelated mechanism keeps it; this
just means a stem a learner already knows now has a predictable, derivable path to these endings
too, when nothing shorter already existed. **If spelling-based stem lookup here ever gets replaced
with a sound-based one "for consistency" with the single-stroke version**, re-derive and verify the
consonant migration for every one of these suffixes first - that was the exact risk this design
choice was made to avoid.

**Three words pinned to a less-terse but more comfortable outline, the first real use of
`src/ergonomics.rs` (`rules/briefs.toml`: `against`, `protect`, `perhaps`).** Scanned the
top-1,000-by-frequency words for the worst `ergonomics::weighted_outline` scores, then checked each
one's own Plover candidate list for a different-shaped answer rather than inventing anything new.
`against` (`TKPWEPBS` vs deployed `STPWEPBS`, score 6 vs 9) cost nothing at all - same 8 keys,
different onset shape Plover already lists. `protect` (`PHREBGT` vs `PREBGT`, score 5 vs 7) and
`perhaps` (`PRAPGS` vs `PRAPS`, score 7 vs 9) each cost one extra key for a real reduction - the
trade the user explicitly asked for. **A fourth candidate, `trouble` (`TRUPBL` vs `TRUBL`, score 6
vs 8), was tried and reverted** - pinning it had no effect at all, because `trouble` also qualifies
for the automatic brevity-ladder pass (`Origin::Short` - see the `ords`/`every short form that is
free is added` design earlier in this log), which independently re-derives and re-claims the
cheaper `TRUBL` regardless of any `[word]` override, and `cheapest()` always prefers the globally
shortest entry for a word, not whichever one the brief table named. **This is a real, structural
limit on this whole approach**: an ergonomics-motivated `[word]` override only sticks when nothing
else in the generator independently reconstructs the word's cheaper natural form - always verify
with `cargo run --release -- resolve -- <old outline>` that it now shows "not in the dictionary"
before trusting an override took effect, the same check that caught this one.

## The core philosophy reversed (day 4): speed over per-word learnability

**This is a genuine, deliberate reversal of this project's original founding value, not an
incremental tweak — recorded here so nobody mistakes it for drift.** Every entry above this line
was written under the original rule: "a learner can read a finite rule and predict a stroke,"
applied to *every* word, which is why so many entries above justify an arbitrary brief as an
exception scoped to short, extremely common words only (`into`, `will`, `under`, `and`) while
treating rules-derived predictability as the default everywhere else. The user explicitly revoked
that default after reflecting on it directly: *"I want some balance, I get that rare words may need
to be learnable but we are making too many words 'easily learnable'... full speed everywhere is my
new ideology. break all of my old rules... we can always build multistroke phonetic fallbacks with
our + join key."*

**What this actually means, precisely** — because "full speed" alone is too vague to build against:
- A word's **primary, cheapest outline no longer needs any individual phonetic or spelling
  justification at all**, for any word, not just common ones. If a shorter or more ergonomic
  outline exists for a rare, multi-stroke word by any legitimate means (a gold-dictionary brief,
  brevity-ladder compression, a globally-optimized reassignment), it should be taken, even if
  nothing about the result is guessable from the word's sound or spelling.
- **The safety net stays, and is the reason this reversal is viable rather than reckless**: the
  `+`-joined, phonetically-derived multi-stroke fallback (the whole `docs/fallback.md` mechanism,
  `Rules::resolve`, the deployed plugin) is explicitly *not* going anywhere. A learner who forgets
  or never learned a word's optimized brief can still compose it sound-by-sound, slower, exactly as
  today. Speed optimization only ever applies to what counts as the *best* outline a real dictionary
  hands out; it never removes the ability to spell a word out by sound as a fallback of last resort.
- This directly motivates treating dictionary generation as a **global optimization problem**
  (assign every word its cheapest-available outline across the whole dictionary at once, not
  commonest-word-first-greedy-never-revisit) rather than a predictability-constrained rules engine
  with hand-picked exceptions - see the live discussion for the specific plan (an exact min-cost
  bipartite assignment over per-word candidates now, local-search refinement for cross-word costs
  like phrase-briefing and inter-stroke ergonomics later). That work is in progress as of this
  entry; treat any claim elsewhere in this doc that a word "should" look guessable as **historical
  record of a now-superseded default**, not a constraint binding future changes.

## The one rule that still overrides everything above

This was stated repeatedly and remains non-negotiable - speed-over-learnability does not touch it,
because it isn't about learnability at all, it's about correctness of method:

**No semantic, fuzzy, or embedding-based matching anywhere in dictionary generation.** Only exact
phonetic containment (is one word's pronunciation exactly a prefix/suffix of another's), exact
spelling-boundary tie-breaks, and exact, auditable cost functions (key count, the ergonomics score,
frequency weight) - including inside any future optimizer. Phonetic containment has a symbolic
ground truth already sitting in the pronunciation data — there's nothing to approximate, so a
learned similarity score would only add a miscalibrated threshold and a new source of false
positives that exact matching can't produce by construction. A global optimizer is not an exception
to this rule: minimizing an exact, readable cost function over a finite candidate set is still exact
computation, not a learned approximation — there is no gradient, no training data, and no model
whose internal weights replace an auditable reason. If a future change wants embeddings, cosine
similarity, or a trained model deciding *which outline a word gets* for *anything* in this pipeline,
that is a reversal of an explicit, considered decision, not a neutral addition — raise it as one.

**The structural one-stroke-per-word policy itself is unaffected by the philosophy reversal above**
— every word still gets exactly one primary single-stroke outline, with unlimited `+`-joined
multi-stroke backups available underneath it. What changed is *how arbitrary that one primary
outline is allowed to be*, not whether the one-outline/many-backups shape exists at all. See the
one-stroke-per-word entry above and
[the table of contents](README.md)'s own opening paragraph for the canonical wording.

## Dictionary generation became a real global optimization problem

**The day-4 philosophy reversal above was implemented, not just declared: `generate()`'s old
commonest-first greedy pass is gone, replaced by enumerate every candidate → peel the easy ones →
solve the rest as a real min-cost assignment problem (`src/generate.rs`: `Candidate`,
`candidate_cost`, `enumerate_candidates`, `solve_contested`).** The two complaints that motivated
this are both fixed directly, not worked around: `best_brief` used to source candidates from
*either* `setup.gold.plover` *or* `setup.gold.lapwing`, gated by a frequency window - lyk's own
rules-derived reading never got a chance to compete at all, which is why `take`'s own short Plover
brief (`TAEBG`) worked but `takes`'s otherwise-identical case (Plover's own listed candidate is the
longer `TAEUBGS`; lyk's own shorter spelling-variant reading, `TAEBGS`, was never tried against it)
didn't - confirmed fixed (`generate::tests::the_take_takes_inconsistency_is_gone_from_the_candidate_pool`).
And a word settled early (commonest-first) could never be revisited once a later, rarer word's own
circumstances might have made a different global arrangement cheaper overall - the root cause the
plan behind this traced `make`=`AEUBG`, `but`=`UT`, the ten stranded-word fixes, and the `on`/
`from`/`no`/`then`/`day`/`which` fragment-check overrides all back to.

**Every word's own candidate pool is now genuinely exhaustive**, merging in one list: both gold
dictionaries' listed outlines (`matches_real_consonants` now a blanket filter on every raw one, not
just a sort key `best_brief` used to apply only when ranking - new rigor over what shipped before),
lyk's own plain rules reading (always present, brief or not), the spelling-told-apart variant for a
homophone group (`rules.variant`, offered alongside the plain reading rather than replacing it - the
solver decides who keeps which, on cost and frequency, the same way it settles any other contested
text), every brevity-ladder shortening, and the full four-step star ladder on top of both the plain
reading and the spelling variant. A `[word]` literal override in `rules/briefs.toml` is the one
exception: it still forces exactly one candidate, a human decision never reopened to competition,
resolved first into `taken` the same way reserved outlines always have been.

**The headline acceptance gate**: all 18 `rules/briefs.toml` `[word]` overrides whose own comments
cited this exact architectural gap (`make`, `but`, `on`/`from`/`no`/`then`/`day`, `which`, and the
ten stranded-word fixes) were removed, and the new pipeline was confirmed to reproduce or beat every
one of them unprompted (`generate::tests::the_acceptance_gate_reproduces_or_beats_every_removed_override`).
Twelve reproduce or beat their own override's exact outline directly. The other six
(`on`/`from`/`no`/`then`/`day`/`which`) are a different shape of result worth spelling out: their
own literal text (`"OB"`, `"PR"`, `"PHO"`, `"THEB"`, `"TAEU"`, `"KH"`) was itself a hand-picked
exploit of a gap in `best_brief` - a half-held chord `matches_real_consonants` would reject from any
ordinary candidate, bypassed only because a literal override skips that check entirely. The new
blanket filter closes that exact gap, so none of those six literal texts is a legal candidate
anymore at all - what the new pipeline reproduces instead, unprompted, is each word's own correct,
full phonetic reading (`OPB`, `TPR`, `TPHO`, `THEPB`, `TKAEU`, `WHEUFP`) - exactly the alternative
each override's own comment already named as what the exploit was avoiding. That is "beats the
override," read correctly: the exploit is gone, and the fallback it was built to improve on is
exactly what ships now.

**Three real bugs were found and fixed while building this, each worth knowing about on its own:**

1. **Peeling by candidate-list length left ~99% of the dictionary "contested."** The first
   implementation tried to settle the easy majority of words before handing the hard remainder to
   the solver by looking for words with exactly one candidate left. That number is almost never one
   for any word with a plain rules reading, because the full four-step star ladder (source 5 in
   `enumerate_candidates`) is *always* present as a fallback, regardless of whether the word's own
   best pick is actually contested by anyone - so nearly every word starts with five-plus
   candidates. Measured directly: 99.3% of the dictionary "contested," and a solver built for "a
   sparse, few-hundred-to-low-thousand-word subgraph" turned a 100,000-word build into a multi-
   minute hang. Fixed by changing the peeling test to a word's own *cheapest remaining* candidate
   being the unique cheapest among every other remaining word (sort each list once, compare heads).
2. **That fix was still unsafe, in a way that silently produced a worse dictionary rather than
   hanging.** A word is only safe to peel when its own cheapest candidate's *text* has no other
   remaining word as a claimant *anywhere* in that word's own list - not merely "no one else's own
   *top* pick is this text." The difference showed up as a real regression: `on`'s own natural
   second choice, `OPB`, has no competing top pick from anyone else (`on` was still holding out for
   its own cheaper, contested `O`), so the far rarer word `gone` - for whom `OPB` genuinely was the
   cheapest, uncontested-by-anyone-else-at-the-top pick - got to claim it immediately, before `on`
   ever got a say. `on` fell all the way to `AUPB` (4 keys) instead of its own correct `OPB` (3
   keys) - worse than even the removed override. Fixed by only peeling a word's cheapest candidate
   when it appears in no other remaining word's list at all, full stop.
3. **Edge weight was first `common - rank`, per the plan's own original formula - measurably wrong
   once built.** The idea was "strictly frequency-ordered, bounded well under `u64` overflow," but
   `common - rank`'s own dynamic range collapses for any reasonably common word once `common` is
   100,000: "he" (rank 17) and "heh" (rank 2,191) differ by over 130x in actual usage count but
   under 2% in `common - rank`. That let a rare word's merely-somewhat-worse fallback out-arbitrate
   a far commoner word's much better option purely because the two words' weights looked nearly
   identical to the solver - measured directly as a real regression (lyk losing to Plover in
   aggregate keys/stroke, not just a small one). Fixed by using `setup.count[word]` - actual usage
   count, the same field `build`'s own "weighted by how often it is said" report already uses -
   which has the dynamic range frequency weighting is actually for, with no overflow risk at the
   scale this dictionary ever reaches.

**A real Hall-violation (more mutually-exclusive words in one connected component than it has
distinct texts for - a genuine multi-way homophone/near-homophone cluster tighter than its own star
ladder can resolve) is still possible, and is handled inside `solve_contested` itself now, not left
to the caller.** Every word gets one extra, private edge straight to the sink, costed at 1,000x that
word's own worst real option (which still scales with that word's own frequency weight, since the
real edges it's computed from already have it folded in) - this is what makes the solver correctly
sacrifice whichever word in an over-subscribed cluster has the least to lose, rather than whichever
one a raw max-flow search happens to run out of augmenting paths on first (confirmed this mattered:
an earlier version of this exact mechanism, before the per-word scaling, once left "cat" - the
common word in a `cat`/`kat`/`katt`/`khat` true-homophone cluster - without any outline at all,
while its three far rarer cluster-mates kept theirs).

**Every `HashMap`/`HashSet`-iteration-order-dependent point in the new pipeline now sorts
explicitly.** Rust's default hasher is randomized per process; collecting a word's own candidates,
a connected component's own members, or a text's own claimant list straight out of a `HashMap`
without an explicit, deterministic order meant a genuine cost-tie's *specific* winner (not the
total cost, which a true tie keeps identical either way) could differ run to run - confirmed
directly: the quote-corpus benchmark's own word-level counts moved by one or two words between
otherwise-identical runs before this fix. This project's whole ethos is exact and reproducible, not
"equally good, whichever one happened to come up" - every such collection point now sorts by
(cost, outline text) or by word text before being used.

**The contested-set-size invariant the whole algorithm choice rests on turned out to be a real,
different number than the plan estimated, not a bug to chase back to the original guess.** The plan
expected peeling to leave "hundreds to low thousands" of words genuinely contested (under 5% of the
dictionary); a real, correctly-peeled run measures roughly a quarter of it. The blanket
`matches_real_consonants` filter's deeper fragment-drops mean far more words now legitimately
converge on the same small handful of very short, nearly-bare outlines than a single-source brief
pool ever produced - a real, structural property of this design, confirmed not to be the 99.3%-style
bug above (see `quality::the_contested_set_after_peeling_stays_a_minority_of_the_dictionary`, set at
a real, measured ceiling rather than the plan's original estimate). What keeps the solver fast at
this scale isn't a small raw contested count - it's that the contested set splits into many small,
mutually-independent connected components (two words share an edge only if they share a candidate
text, transitively) rather than one giant tangle, so `solve_contested` runs once per small component
instead of once over the whole quarter of the dictionary at once.

**Net result, measured against the same quote-corpus benchmark and the same README benchmark this
session's earlier entries already cite**: lyk's aggregate keys across the 103-passage corpus went
from 4,640 to 4,409 (now 6.1% cheaper than Plover's 4,694 and 12.5% cheaper than Lapwing's 5,039, up
from 1.2%/7.5%); the words-individually-worse-than-Plover share, the one number this rewrite was
expected to cost something on, ended up landing back within a hair of its original value (9.5% ->
9.9%) once the peeling bug above was fixed, not stranded at the 11-12% an earlier, buggy measurement
of this same rewrite briefly showed. The README's own overall number moved from 3.40 to 3.37
keys/stroke, still beating Plover's 3.51 -> 3.52 and Lapwing's 3.93 -> 3.94. `quote_corpus`'s
thresholds and the README's own tables were both raised/refreshed in the same change, per this
project's established practice of never leaving a number stranded below what the theory now
actually does.

**A blanket fragment-safety filter on gold-brief candidates was added, then reverted the same
day, for directly contradicting the day-4 philosophy reversal (`gold_candidates`,
`src/generate.rs`).** The solver-rewrite plan (above) specified rejecting any raw Plover/Lapwing
candidate `matches_real_consonants` flagged as holding only part of a real sound - reasonable
under the *old* "every outline should be sound-derivable" philosophy, since that's exactly the
rigor `best_brief` lacked. But the plan was written and approved in the same session as, and
without re-checking against, the explicit reversal that a candidate holding no trace of a word's
own sound is no longer disqualifying by itself. The filter forced `which`, `on`, `from`, `no`,
`then`, and `day` back to their full phonetic readings, undoing six fixes made earlier the same
session specifically to shorten them - confirmed as a real regression when the user named `which`
→ `KH` as their favorite example of the new philosophy, immediately after the rewrite had taken
it away. Reverted: a raw gold candidate is now offered regardless of whether it holds a complete
or only a partial real sound: both the raw and `drop_fragments`' own, more aggressive repair
compete purely on cost, same as everything else. Net effect was not neutral - it was a further
*improvement*, not just restoring the six words: aggregate savings rose again (6.1%/12.5% ->
7.5%/13.8% vs Plover/Lapwing), word-level losses to Plover dropped (9.9% -> 5.7%). **If a future
change wants to reintroduce sound-correspondence as a requirement for any candidate, that is
reopening the day-4 reversal, not a neutral correctness fix** - the two are in direct, confirmed
tension, and the reversal is the one the user actually wants.

**The ergonomics model was rebuilt from a real hand-kinematics literature review, overturning its
own founding assumption (`src/ergonomics.rs`).** The original model (see its earlier entry above)
taxed the pinky specifically as "the weak finger" and weighted every row-mismatched adjacent finger
pair identically, both chosen by eye. A literature review (Häger-Ross & Schieber, *J Neurosci* 2000,
instrumented-glove finger-individuation measurements; Zatsiorsky/Li/Latash 1998 on multi-finger
force enslaving; standard hand anatomy on shared extensor tendons) found **the ring finger, not the
pinky, is the least independently-movable digit** - individuation indices of ~0.978 (index), ~0.944
(little), ~0.936 (middle), ~0.903 (ring), out of 1.0. Index and little both have at least a partial
independent extensor tendon; middle and ring share tendon slips with no independent muscle of their
own at all, and ring measures worst of the two. Revised: row-transition and gap costs are now
weighted by *which* fingers are involved (`index`=1.0x, `middle`/`little`=1.3x, `ring`=1.8x, a
direct, deliberately-conservative linear mapping from the measured individuation spread, kept under
2x per the research's own caution against overfitting an ~8%-spread proxy into a dramatic
multiplier) instead of a flat per-transition/per-gap constant. The pinky-usage tax is kept, but
re-justified on grip-strength/leverage research and this layout's own structural fact (the right
pinky alone owns two columns) rather than on independence, since the independence data says pinky
is *not* the worst digit - folding it into the same coupling table would have misattributed the
reason. Same-finger double presses (`TK`, `PW`) stay free, the one factor the research fully
confirmed as already correct. **A real, stated ceiling, not completeness**: the one study that
measured chord-typing performance directly against a motor-difficulty model (Raij/Gopher/Kimchi
1987) needed a second, independent "pattern-recognizability" factor to reach ~60% explained
variance - this module still doesn't attempt memorability, only the biomechanical half of the
picture. The dictionary-wide score scale grew roughly 7-8x as a direct consequence (top-1,000
average 2.05 -> 9.99 on the old vs. new scale), so `the_real_dictionary_stays_within_known_
ergonomic_ceilings`'s ceilings and its "bad" cutoff (8 -> 40) were rescaled proportionately, not
loosened - measured against the real post-revision distribution the same way every other threshold
in this project is. No change to `quote_corpus`'s numbers resulted (ergonomics remains a small
tie-break term under `candidate_cost`'s stroke/key weighting, and no candidate in that 103-passage
corpus happened to be exactly tied on strokes+keys with a different ergonomics ranking under the
new weights) - this revision is about correctness and rigor for future tie-breaks, not a
terseness win in itself. **If this gets reverted to flat per-transition weighting "for simplicity,"
it's reintroducing an assumption (pinky is the weak finger, all mismatches cost the same) the
literature specifically contradicts** - re-derive the research summary above before touching the
coupling weights, don't just restore the old numbers.

**The backup-entry composition pass (`src/generate.rs`, see `docs/syllables.md`) now arbitrates a
within-round text collision by cost and frequency, the same way the solver rewrite above already
fixed primary outlines, instead of leaving it first-come-first-served.** The solver rewrite
deliberately left this pass alone (it has to stay iterative - a round's own compositions depend on
the previous round's committed entries, so it can't be folded into one global solve), but
`try_add_backup` kept whichever of two colliding words `generate`'s own round loop happened to
visit first, with no cost or frequency comparison at all - the exact unfairness the rewrite fixed
everywhere else, just left over here. Worse than merely unfair: since that visit order comes from
iterating a `HashMap`'s own keys (`word_outline`), and Rust's default hasher is randomized per
process, this made the backup pass - and with it, the deployed dictionary and the quote-corpus
benchmark - genuinely non-deterministic across runs, not just "equally good, whichever word
happened to come up." Confirmed directly: two consecutive `build` runs of the pre-fix binary,
nothing else changed, differed on 259 of roughly 105,000 outline-to-word mappings, and
`quote_corpus`'s own word-level counts (and total key count) swung between runs of the unfixed
`cargo test` binary too.

Fixed by splitting `try_add_backup` into three pieces: `compose_backup` (the fragment-safety check
and text rendering, same as before, just without committing anything yet), `arbitrate_backup_round`
(new - groups one round's full list of composed candidates by text and, for any text more than one
candidate wants, keeps only the one minimizing `weight(word) * candidate_cost(outline)`, the
identical `edge_cost` formula and `setup.count`-based frequency weighting the real solver already
uses - no second, parallel cost system), and `commit_backup` (the final `taken` check and insert,
unchanged, still first-come-first-served but now only *across* rounds, where that is actually
correct: an earlier round's winner already committed fair and square under this same rule). Every
round now collects every direction's every candidate before committing any of them, instead of
committing eagerly as each is found. A collision's loser - whether cost-arbitrated away within the
round, or simply already `taken` from an earlier round - still counts in `backup_skipped`, so that
report line stays accurate. Covered by a new, standalone unit test
(`backup_round_arbitration_picks_lowest_weighted_cost_not_whoever_is_tried_first`) that feeds
`arbitrate_backup_round` the same two colliding candidates in both orders and checks the winner
doesn't move.

**One honest wrinkle, not a flaw in the fix**: a within-round collision is always on the exact same
rendered outline text, which means the same outline, which means `candidate_cost` is identical for
every contender in a group - the formula's cost term cancels, and the arbitration reduces, in every
real collision found, to simply "the lower-frequency word wins," not "the more common word gets the
nicer outline" the way intuition might expect. This is the formula this change was specified to use
(mirroring the solver's own `edge_cost` exactly, deliberately not inventing a new one), so it is
intentional, but worth flagging rather than glossing over.

**Measured effect**: a full build finds 4,838 real within-round collisions across roughly 105,000
words - not rare at all. One concrete example: `spade` (frequency weight 1,796) and `spayed`
(weight 76) both compose to the exact same text, `SPAEUD`; under this fix, `spayed` keeps it every
run, and `spade` falls back to its own separately-derived `SPAED` - no worse off (one fewer key,
if anything). `quote_corpus`'s own numbers land squarely inside the range the *unfixed* code's own
run-to-run noise already covered (4,341-4,342 total keys observed across repeated runs of the old
binary); the fixed binary now settles at 4,342 on every single run. No threshold in that file
needed raising - there is no real improvement or regression to bank here beyond the noise band
this fix eliminated, which is itself the point. **If this gets reverted to eager, per-candidate
commits "for simplicity," the backup pass goes back to being non-deterministic across runs**, not
just unfair in the abstract - re-confirm the 259-mapping, two-identical-runs test above before
assuming a revert is harmless.

**A second, much larger `quote_corpus` benchmark over real Project Gutenberg prose, run side by
side with the 103 hand-picked passages rather than replacing them.** A prior read-only research
pass raised a fair concern about the original corpus (`src/quote_corpus.rs`'s `PASSAGES`): 103
lines picked by a person, even one trying to be fair, is small enough that nobody could rule out
unconscious cherry-picking toward sentences that happen to flatter lyk's own brief list. The fix
isn't to delete the hand-picked corpus (it's cheap, fast, and still a real regression trip-wire)
but to add a much bigger, mechanically-sampled one nobody hand-picked at all, and compare the two
side by side for a cycle before trusting either alone. `src/fetch.rs` now downloads five
pre-1929, public-domain Gutenberg books across different registers into `data/corpus/` (not
committed, same as every other `data/` source): *Pride and Prejudice* (Austen, 1813, `files/1342/
1342-0.txt`), *Adventures of Huckleberry Finn* (Twain, 1884, `files/76/76-0.txt`), *A Tale of Two
Cities* (Dickens, 1859, `files/98/98-0.txt`), *Moby-Dick* (Melville, 1851, `files/2701/2701-0.txt`),
and *Walden* (Thoreau, 1854, `files/205/205-0.txt`) - the same transcendentalist tradition
`PASSAGES` already draws several of its own lines from, in full this time. A new, dependency-free
module, `src/corpus_extract.rs`, turns each raw download into short passages: strips the standard
`*** START OF ... ***`/`*** END OF ... ***` boilerplate markers, joins each blank-line-delimited
paragraph's wrapped lines and drops anything that reads as structure rather than prose (a heading,
an `[Illustration: ...]` caption - no lowercase letter, or a leftover `[`/`_` formatting marker),
splits on `.`/`!`/`?` with an abbreviation list (`Mr`, `Dr`, `St`, ...) and a single-capital-initial
check so "Mr. Darcy" and "J. Austen" don't get cut in half, keeps only 8-20 word sentences of
ordinary prose (no stray digits or brackets), and samples every Nth sentence (a fixed stride, not
random) down to roughly the target count - all unit-tested in isolation in the same file. A new
test, `lyk_beats_plover_and_lapwing_across_extracted_gutenberg_prose`, runs the identical scoring
code (`quote::rows_for`/`quote::cost`, same as the original) over the resulting 416 passages, with
its own threshold module (`extracted_threshold`) calibrated the same way as the original: measured
first, set a few points under. Needs `cargo run --release -- fetch` to have downloaded the books;
panics with that instruction rather than silently skipping if they're missing. Both tests share the
one production-scale dictionary build the whole suite already shares, so the second test adds
negligible wall-clock time to `cargo test --release` - the fixed dictionary-build cost (several
seconds) dominates either way; scoring 416 passages instead of 103 is sub-second extra work.

**One real formatting bug found and fixed along the way, worth flagging since it would otherwise
silently bias any text pulled from this era's prose against lyk specifically.** Gutenberg's own
plain-text convention writes an em dash as two bare hyphens with no surrounding space
(`word--word`), and this era's prose hyphenates whole multi-word phrases far more freely than
modern English does (`four-and-twenty`, `bread-and-cheese`, `printing-office`,
`Season-on-the-Line`). Left alone, either one reads as a single whitespace-delimited token, and
`quote::clean` (shared, unchanged, by both corpora and the live `quote` command) strips the
punctuation but keeps the letters - fusing two or more real words into one nonsense word
(`candlesthats`, `fourandtwenty`, `bathingplace`) that costs lyk an expensive spelled-out fallback
outline for a "word" that doesn't exist, while Plover and Lapwing simply have no entry for it
either and are silently excluded from that word's comparison entirely (`score`'s own
`if let (Some(ours), Some(theirs))` pattern) - inflating lyk's aggregate key total with no
counterweight on the other side, over a pure formatting artifact. `corpus_extract::normalize_dashes`
fixes this at the source by turning every hyphen and em/en dash into a literal space before
sentence-splitting, so a hyphenated phrase becomes separate real words - the fair, representative
choice anyway, since this theory's whole join-key design (`docs/join-key.md`) already treats
word boundaries as explicit and types a hyphenated phrase as separate strokes for its separate
words, never as one fused compound entry. Confirmed directly: before this fix, 374 words had a lyk
outline but no Plover/Lapwing entry at all, totaling 5,454 keys; after it, 322 words and 3,769 keys
- the remainder is genuine proper nouns and period vocabulary (`netherfield`, `pemberley`,
`queequeg`, `breezelessness`), not a tokenization bug. **If `normalize_dashes` gets simplified back
to only handling `--`/em-dash "for clarity," every hyphenated phrase in this corpus goes back to
being silently mangled into a fake word** - re-run `cargo test --release
lyk_beats_plover_and_lapwing_across_extracted_gutenberg_prose -- --nocapture` and check the "more
keys" and aggregate-savings lines haven't quietly gotten worse before assuming it's harmless.

**Measured, real numbers - and one genuinely surprising result among them, not swept under a
rug.** Today's run of the original 103-passage corpus (the baseline this entry's own thresholds
track, now ahead of this session's solver-rewrite threshold raises - see the "A real test suite"
entry above, whose own quoted 58.3%/73.8%/18.2%/33.0% numbers predate that rewrite and are stale
relative to current code): lyk beat Plover outright on 79/103 (76.7%) and Lapwing on 92/103
(89.3%); of 1,216 words, lyk cost fewer keys than Plover on 24.8% and Lapwing on 40.2% (more on
only 5.7%/2.5%); aggregate keys lyk 4,341 vs. Plover 4,694 vs. Lapwing 5,039 (lyk 7.5% cheaper than
Plover, 13.9% cheaper than Lapwing). The new 416-passage extracted corpus: lyk beat Plover outright
on only 177/416 (42.5%) and Lapwing on 201/416 (48.3%); of 5,595 words, lyk cost fewer keys than
Plover on 21.9% and Lapwing on 34.5% (close to the hand-picked corpus's own 24.8%/40.2% - individual
words are not where these two corpora disagree), more on 6.7%/3.1%; but in aggregate, lyk is
*more* expensive than both - 22,867 keys vs. Plover's 20,384 (12.2% worse) and Lapwing's 21,313
(7.3% worse). That aggregate flip is real and explained, not noise: real public-domain fiction is
dense with proper nouns and period-specific rare words Plover and Lapwing have no entry for at all
(see the formatting-bug paragraph above for the exact count - 322 words, 3,769 keys, all landing on
lyk's side of the ledger with zero counterweight on the other), which the clean, modern-vocabulary
103 essentially never hits. **This complicates, rather than confirms or refutes, the cherry-picking
concern that motivated adding this corpus**: the per-word numbers say the rules themselves aren't
meaningfully different on real prose than on the hand-picked lines, but the *aggregate* benchmark
headline number both corpora are built around turns out to be sensitive to a corpus's own
proper-noun density in a way that has nothing to do with how good the theory is - worth watching
before leaning on either corpus's aggregate-savings number alone in the future. The extracted
corpus's thresholds (`extracted_threshold` in `src/quote_corpus.rs`) are set a few points under
these measured numbers, same practice as everywhere else in this project - `AGGREGATE_SAVINGS_PCT_
PLOVER`/`_LAPWING` are deliberately negative (`-14.0`/`-9.0`), not a typo, to honestly reflect what
this corpus actually measures rather than silently exempting it from that assertion. **If these
negative thresholds get "fixed" to positive numbers without re-measuring, the test will simply fail
on the very first `cargo test` run** - re-run with `--nocapture` and read the real number before
touching either threshold module.

**Audited the top 20 Category-B (stray-fragment-leftover) words by usage weight from
`dump_stray_fragment_leftovers` (`src/rules.rs`); no `rules/briefs.toml` change resulted, and that
is the correct outcome, not a dodge.** The post-reversal philosophy (see the "core philosophy
reversed" entry above) already says a candidate holding only part of a required multi-key chord is
fine as long as it's cheapest, including a literal gold-dictionary entry - so the test applied here
was objective: is each word's *exact deployed outline* a real, literal entry in Plover's
(`data/dictionaries/plover-main.json`) or Lapwing's (`data/dictionaries/lapwing-base.json`) own
dictionary for that word? Checked directly against both files (the same two `Gold` loads, see
`src/gold.rs`) via `cargo run --release -- explain <word>`, not by eye. 19 of the 20 - `that` (TA),
`on` (OB), `no` (PHO), `like` (HRAOEUB), `got` (TKWOT), `from` (PR), `going` (KPW-G), `them` (THEP),
`then` (THEB), `day` (TAEU), `than` (THAP), `guys` (TKPAOEUS), `guy` (TKPAOEU), `which` (KH),
`believe` (PHREF), `next` (TPHEGT), `seen` (SAOEB), `guess` (TKWES), `open` (OEP) - are confirmed
verbatim in Plover's or Lapwing's own listing for that exact word: a real, established convention
these rules happened to reproduce, not an accident of `drop_fragments`'s own repair logic. Overriding
any of these would mean lyk diverging from steno convention for no benefit, so none were touched.

**The 20th, `beautiful` (deployed `PW-FL`), is not a literal gold entry, but turned out to be a
diagnostic false positive, not a real defect - confirmed experimentally, not assumed.** Gold's own
shortest single-stroke answer for this word is `PWAOUFL` (both Plover and Lapwing list it; lyk's
own full-phonetic two-stroke reading, `PWAOUT/-FL`, is also a literal Plover/Lapwing entry but costs
an extra stroke). Temporarily pinning `beautiful = "PWAOUFL"` and re-running the diagnostic
reproduced the *identical* flag (`onset /B/ (PW) stray=W; onset /Y/ (KWR) stray=W`) on gold's own
literal, fully-phonetic candidate - proof the flag isn't about which candidate wins, since even the
dictionaries' own real answer trips it. Root cause: `explained_elsewhere` (`src/rules.rs`) ORs in
every *other* syllable's own onset/coda target chord unconditionally, regardless of whether the
final outline actually spells that other syllable's sound at all. Here, the last syllable's onset
`F` has a plain target of `TP`, which shares the `P` key with the first syllable's `B Y` cluster
target `PW` - so `explained_elsewhere` strips `P` out of the first syllable's own onset bits as
"already accounted for," even though no candidate for this word ever puts a `T` anywhere near its
first stroke; `beautiful` never had `TP`'s own `T` down to begin with. That false subtraction leaves
only `W`, which then reads as a partial hit against both `B`'s target (`PW`) and `Y`'s target
(`KWR`) - a bug in the *checker*, not in outline selection, and unfixable by picking a different
candidate, since every real candidate shares the same first-syllable cluster and last-syllable `F`.
Left `beautiful` alone (no override - one would be pure churn, since the flag follows the word, not
the outline) and made no change to `explained_elsewhere` itself: this is the same shape of bug the
`district`/`describe`/`captain` fix already solved for a *shared coda*, now found going the other
direction (a *later* syllable's onset clashing with the *first* syllable's own onset cluster) -
`explained_elsewhere` would need to check that the other syllable's target chord is actually present
in the candidate's own bits before subtracting it, not just that the syllable exists. **If someone
revisits `dump_stray_fragment_leftovers`'s own word list later and sees `beautiful` (or anything
built from an onset cluster whose own consonants recur as a later syllable's plain onset) still
flagged, re-derive this analysis before assuming it needs a brief - check whether the flag survives
swapping in the word's own literal gold candidate first, the same test used here.**

**Correction to the entry immediately above this one: the extracted-corpus "aggregate flip" was a
real bug in `score()` itself, not an honest property of the corpus - found and fixed, not merely
documented.** The entry above describes `total_keys_lyk` (lyk's key total summed over *every* word
it resolves) being compared against `total_keys_plover`/`total_keys_lapwing` (each summed only over
words *that theory* has an entry for) and calls the resulting "aggregate flip" real and explained.
That framing was wrong about what kind of problem this was: comparing a sum over one population
(all words) against a sum over a different, smaller population (shared words) isn't a surprising
property of proper-noun-dense prose, it's an apples-to-oranges arithmetic error - the "explanation"
in the prior entry was actually a description of the bug's mechanism, not a justification for
leaving it. Fixed in `src/quote_corpus.rs`: `Stats` now tracks `total_keys_lyk_vs_plover` and
`total_keys_lyk_vs_lapwing` separately, each summed over exactly the same word population as the
gold theory it's compared against (see their doc comments on `Stats` for the exact reasoning);
`total_keys_lyk` is kept as a distinct, clearly-labeled "full coverage" figure in `report()`'s
output, never mixed into a savings ratio. The per-passage win/loss tally (`passage_wins_plover`
etc.) had the identical bug one level up - `p_keys` (lyk's whole-passage total) was compared against
`l_keys`/`w_keys` (each gold theory's shared-vocabulary total) - and is fixed the same way.

**The corrected numbers reverse the prior entry's headline finding entirely.** Both corpora now
show lyk cheaper than both theories, in aggregate, by consistent margins: the hand-picked 103 at
9.97% cheaper than Plover and 18.02% cheaper than Lapwing (passage win rate 85.4%/97.1%, up from the
stale pre-fix 76.7%/89.3% quoted above, which had the identical passage-level bug); the 416-passage
extracted corpus at 7.20% cheaper than Plover and 14.35% cheaper than Lapwing (passage win rate
80.8%/95.0%, not the prior entry's 42.5%/48.3%). That consistency between a hand-picked and a real,
unpicked corpus is the actual answer to the cherry-picking concern that motivated building the
extracted corpus in the first place: the win is real, not an artifact of which 103 passages got
picked, and it was never actually in doubt - the measurement was. Per-word numbers are essentially
unchanged by this fix (they were never part of the bug), confirming the prior entry's own aside that
"individual words are not where these two corpora disagree" was correct even though its aggregate
conclusion wasn't. Both `threshold` and `extracted_threshold` in `src/quote_corpus.rs` are
recalibrated to these corrected numbers, a few points under each as usual;
`AGGREGATE_SAVINGS_PCT_PLOVER`/`_LAPWING` for the extracted corpus are positive again (`6.0`/`13.0`,
not `-14.0`/`-9.0`) - if a future change makes them need to go negative again, that is a real
regression to investigate, not a number to "fix" by reverting this entry's logic.

**Phrase-briefing: two already-settled single-stroke primaries merged into one new, unclaimed
stroke when their keys are disjoint.** `setup.bigrams` (Norvig's Google Books Ngrams, loaded since
the ergonomics-model session but explicitly marked unused pending this work) finally gets a
consumer. Two candidate mechanisms for a phrase entry's key were considered: naive concatenation
(a word's own stroke sequence followed by the other's, joined normally) was rejected as a measured
no-op - it costs exactly `strokes(w1) + strokes(w2)`, identical to striking the two words
separately, nothing for the entry to actually do. Merging the two words' own single-stroke
*primaries* into one brand-new stroke (their bitwise OR, when disjoint) is the only one of the two
that moves any number this project measures: a real 2-strokes-to-1 compression. See
[phrase-briefing](phrases.md) for the full mechanism, scope boundary, and reasoning - this entry
covers only what was measured and decided, not re-derived here.

Scoped deliberately narrow for this first increment: both words' own settled *primaries* only
(never a bonus Short/Alternate/Backup entry, even a cheaper one - a primary is this project's most
stable invariant, and phrase-briefing is new enough to want the simplest possible correctness
argument), single-stroke components only (no reaching into a multi-stroke word's own join-key
structure), no phrase chaining (3+ words), a single non-fixed-point pass run once after the
backup-composition pass's own fixed-point loop finishes. `Origin::Phrase` is a new variant;
`generate::single_stroke_stems` (feeds `Rules::resolve`'s stem-recognition fallback - the `explain`
command and the deployed keymux WASM plugin's own fallback source) had to add it to its existing
`Origin::Suffix` exclusion, since a phrase's own "word" is two words' text, not a real single word a
continuation stroke could ever sensibly follow - confirmed by reading `resolve` in full, not just
tracing the one call site: `resolve` only ever *consumes* whatever map it's handed, so
`single_stroke_stems`'s own filter is the only place this needed fixing.

**The real eligible-set size was measured before picking a cutoff, not guessed.** The planning
pass's own placeholder, N=300 (ranked by raw bigram count), was explicitly flagged as unmeasured.
Scanning `setup.bigrams` (245,803 vocabulary-filtered pairs) sorted by count and checking each
prefix against the real, built dictionary: top 300 by count yields only 108 real (eligible *and*
still-unclaimed) phrase entries; the yield doesn't taper off sharply going further out - roughly a
third of any prefix of the sorted list converts into a real entry all the way past rank 10,000 (top
1,000 → 346; top 3,000 → 994; top 10,000 → 3,123; top 30,000 → 8,332). Chose **`PHRASE_TOP_N` =
10,000**: raw counts at that cutoff are still in the low millions (comfortably above the point
where a pair's commonality starts looking like coincidence rather than habit), and the real yield
(3,123 entries in the measured build) is substantial, not a token gesture. Full table and method in
[phrases.md](phrases.md)'s own "The threshold" section.

**A hand-worked check against "of the", "in the", and "I am" (per the verification plan) found a
real, honest mix, not a uniform win.** "of the" - the single highest-count bigram in the whole
corpus (2,766,332,391) - has genuinely disjoint primaries (`-F`/`-T`) and its merged stroke (`-FT`)
was genuinely free; it is the clearest, highest-value real hit this mechanism produces. "in the" is
*also* genuinely disjoint, but its merged stroke (`TPH-T`) was already claimed by `antonio` - an
honest miss, not a bug. "I am" surfaced a real, pre-existing data wrinkle: the bigram corpus's own
lowercase `"i"` is this project's single *letter* "i", not the capitalized pronoun (CMUdict/the
frequency corpus can't tell them apart; the letter won that one shared slot - see `generate()`'s own
comment on the pronoun "I"'s carve-out) - so `("i", "am")` is mechanically "letter i" + "am", and its
merged stroke (`AOEUPL`) was already claimed by the contraction "i'm" regardless. No incorrect
lowercase-"i" phrase text has ever shipped from this, but it's worth re-checking if `PHRASE_TOP_N`
is ever raised far enough for a different "i"-led bigram to win a free stroke under the same quirk.

**`quote_corpus.rs` gained a phrase-aware scoring extension, reported as its own, separate figures -
and it surfaced a real, honest lesson about which metric actually matters.** A naive
"total keys with phrases vs. without" comparison looked like a wash on the 103-passage corpus (0 net
change) and a very slight *regression* on the larger 416-passage corpus (-4 keys) - not a bug: a
phrase's merged stroke is, by construction, the bitwise OR of two disjoint strokes, so its key count
is always exactly the sum of the two words' own *primary* key counts, never fewer - merging only
ever drops the *stroke* count, by exactly one per hit, never the key count. The tiny net key
regression on the larger corpus comes from a second-order interaction: `generate::cheapest` credits
each word with its own globally cheapest entry of *any* origin (occasionally a backup cheaper than
that word's own primary - `sit`'s backup `ST` versus its own primary `SEUT`), while a firing phrase
is necessarily built from both words' own primaries specifically. Once this was understood, the
benchmark was changed to report *strokes* as the headline phrase-aware number (keys kept alongside,
for transparency) - strokes are the number this mechanism was built to move, and on both corpora
they strictly improve: 105 fewer strokes on the 103-passage corpus (1,266 → 1,161), 492 fewer on the
416-passage corpus (6,756 → 6,264) - these exact counts shifted slightly from the numbers first
measured here once the `explained_elsewhere` fix below changed which candidates compete, but the
mechanism's own real effect (strictly fewer strokes, roughly flat keys) is unchanged. **Do not
revert to a keys-only phrase-aware metric** - it
measures the wrong thing for this mechanism and will look flat or slightly negative even when the
feature is working exactly as designed.

**Fixed the real root cause behind `beautiful`'s diagnostic false positive (the entry above left it
unfixed, correctly, since the fix wasn't understood yet) - `explained_elsewhere` (`src/rules.rs`)
was subtracting bits a later syllable's own sound merely *intended*, not ones it actually struck on
the stroke being checked.** `explained_elsewhere` ORs every *other* syllable's own onset/coda target
chord into "already explained" bits unconditionally - it never checked whether that target's own
keys were actually present on the stroke at all. Concretely: `beautiful`'s last syllable's onset
"f" has a plain target of `TP`; its own gold brief, `PWAOUFL`, never has a `T` down anywhere, so
"f"'s sound isn't struck on this stroke at all - but `explained_elsewhere` subtracted `TP`'s `P` key
from the *first* syllable's own onset-fragment check regardless, since all that mattered before this
fix was that a later syllable existed, not whether its sound was actually there. Fixed by requiring
full containment - `bits & target.0 == target.0`, not just `syllable.len() > exclude` - before
treating a target as explained; this doesn't disturb the cases `explained_elsewhere` exists for
(`district`/`describe`/`captain`, see its own doc comment), where the other syllable's target really
is the stroke's whole content, not just a partial trace.

**Real impact, measured, not assumed: this was never a one-word bug, and it is not a diagnostic-only
change either - an earlier version of this entry claimed it was, from a flawed before/after
comparison (both "before" and "after" snapshots were accidentally built from the same, pre-fix
`rules.rs`, so the diff trivially showed nothing). Redone correctly, it shows a real, measurable
effect.** Re-running `dump_stray_fragment_leftovers`: Category B (stray leftover) dropped from 5,852
words (10.23% of words, 6.28% of weighted typing) to 2,950 words (5.159%, 5.890%) - nearly halved.
Rebuilding `out/lyk.json` from the real committed (pre-fix) `rules.rs` and from this fix, properly
isolated this time (one file reverted to `HEAD`, built, restored, built again, diffed both outputs
directly): **3,739 of 60,377 distinct words land on a different outline**, cascading through backup
composition and even which bigrams win a phrase-briefing merge (since both pull from the same
settled primaries). The headline frequency-weighted numbers move slightly against raw terseness -
overall keys/stroke 3.31 → 3.32, with every syllable tier at 2+ syllables also very slightly higher
(see this session's README table updates) - because the old, buggy `explained_elsewhere` was
*over*-stripping bits it wrongly treated as explained, which by accident often produced a shorter
(if mislabeled) repair candidate; correcting the check means some of those words lose that accidental
extra compression. **Surfaced this exact tradeoff - correctness of a still-current, documented policy
(README's own "Main features": a candidate may be arbitrary or a clean drop, never a confusing
partial fragment) versus this session's speed-above-nearly-everything direction - and the fix was
kept anyway**: the cost is small (≈0.3% on the overall number) and, per that explicit choice, not
worth keeping a bug whose only virtue was accidentally overachieving on a number nobody vouches for
dishonestly. If a future audit of this fix ever needs to re-derive why the dictionary's real output
changed here, this is the actual mechanism - not "none, it was diagnostic-only."

**A second, separate, genuinely unfixed bug remains in `beautiful` specifically - documented, not
swept under the rug.** `PWAOUFL`'s first syllable has *two* onset tokens, "b" (target `PW`) and "y"
(target `KWR`) - both legitimately struck at once on the same stroke (the brief's own real content).
"b"'s own flag is gone after this fix. "y"'s is not: "y"'s target `KWR` shares its `W` key with "b"'s
own, separate, legitimate `PW` - since "b" genuinely does strike `W`, checking "y"'s token against
the *same shared* onset bits finds a real partial overlap that has nothing to do with cross-syllable
explanation at all, since both tokens live in the *same* syllable. `explained_elsewhere` only ever
excludes *other syllables'* fully-struck targets - it has no notion of a *sibling* onset/coda token
within the same syllable explaining away a key that token legitimately needs too. Confirmed via
`rules::tests::beautiful_s_cross_syllable_false_flag_is_fixed_but_a_separate_sibling_token_overlap_
remains`, which asserts the real, current behavior (fixed half, unfixed half) rather than papering
over it. **Deliberately not fixed here**: a sibling-token-aware version would need to change what
counts as "explained" for *every* word whose onset or coda cluster has component tokens sharing a
physical key - given this narrower, already-understood fix alone already moved 3,739 words' outlines
(see above), a sibling-token-aware version should be assumed to have at least as broad a reach, not
assumed safe by analogy. Revisit only with the same before/after whole-dictionary diff and real
`quote_corpus`/README numbers this fix was ultimately measured against, and expect to make the same
kind of explicit speed-versus-correctness call this entry records.

**Phrase-briefing v2 (letting a word's cheaper `Origin::Backup` entry stand in for its primary as a
phrase component, not just `Origin::Brief|Rules|Spelling|Ladder(_)`) was measured and found not worth
building - a negative result worth recording, not a dead end to silently drop.** The idea (plan at
`/home/fib/.claude/plans/phrase-briefing-v2.md`, which also considered and rejected 3+-word chaining
for lack of any real trigram data source) was gated on a real measurement before writing any merge
logic, the same discipline `PHRASE_TOP_N` itself was chosen with. Real counts against the built
dictionary: 89 words have a multi-stroke primary but a single-stroke `Backup` entry (the plan's own
structural reasoning predicted ~0 here - a real, minor correction: direction-(b) backup composition's
stem lookup can pull from an *earlier round's own Backup entry*, not only a primary, so a chain of
backups can occasionally end up single-stroke even when the primary never was); 224 words have a
single-stroke primary *and* a cheaper single-stroke `Backup` (the real `sit`/`ST`-style count). Despite
313 candidate words between the two, letting them compete for a phrase merge at `PHRASE_TOP_N =
10,000` only added **7 more free entries** (3,119 → 3,126) from **10 more eligible candidates** (5,257
→ 5,267) - two orders of magnitude below the plan's own "material" bar (at least low hundreds, a
visible fraction of the existing ~3,108). Almost none of the 313 candidate words happen to also sit in
a top-10,000 bigram whose merge is both disjoint and still unclaimed. **Not implemented** - no
`phrase_component_strokes` function, no change to the phrase pass's call site. The diagnostic that
measured this (`generate::tests::dump_backup_phrase_component_gate`, `#[ignore]`d) is kept, the same
way `dump_phrase_eligible_set_sizes` was kept after informing `PHRASE_TOP_N`'s own choice - if
`PHRASE_TOP_N` is ever raised substantially, or the backup-composition pass changes meaningfully, this
is the diagnostic to re-run before assuming the conclusion still holds, rather than re-deriving it.

**The sibling-token gap the entry above left deliberately open is now fixed - after two false starts,
both caught by measurement and reverted before landing, not assumed safe by analogy.**
`explained_elsewhere` (`src/rules.rs`) only ever cleared bits belonging to some *other syllable's* own
onset/coda target; it had no notion of a *sibling* token within the *same* syllable explaining away a
key a different sibling's own target also needs. `beautiful`'s own gold brief `PWAOUFL` is the worked
case the prior entry already diagnosed: its first syllable has two onset tokens, "b" (target `PW`) and
"y" (target `KWR`), both legitimately struck at once, sharing the `W` key between two completely
different chords - "b"'s own check correctly saw its full `PW`; "y"'s own check, run against that same
shared bits, saw only the stray `W` of its own `KWR`, nothing to do with "y" being a fragment of
anything.

**First attempt, reverted: let any other token's fully-struck target explain a bit away, same
syllable or not, no further condition.** This is the most direct generalization of the existing
cross-syllable rule, and it does fix `beautiful` - but `cargo test --release rules::tests::
dump_stray_fragment_leftovers -- --ignored --nocapture`, re-run before calling it done, showed Category
B (stray leftover) *rising* from 2,950 to 3,024 words, not falling. `film`'s coda is two tokens, "l"
(target `-L`, one key) and "m" (target `-PL`, two keys) - Plover's own outline, `TPEUPL`, folds "l"
entirely into "m"'s own `-PL` chord; there is no separate `-L` key struck at all. Treating "l"'s own
trivially-always-fully-struck single-key target as a legitimate explaining source subtracted the very
`L` key "m"'s own two-key chord needs, wrongly turning a genuinely complete `-PL` into a reported
fragment (`frank`'s "ng"/"k" pair regressed the same way). Reverted before it ever reached a
before/after dictionary diff.

**Second attempt, also reverted: restrict a same-syllable sibling's explaining power to multi-key
targets (`count_ones() > 1`).** This blocks "l" (`-L`, one key) correctly, fixing `film` - but
`frank`'s own coda tokens are "ng" (target `-PBG`, three keys) and "k" (target `-BG`, two keys), and
"k"'s own two-key target is *itself* a subset of "ng"'s three-key target; a two-key target clears a
`count_ones() > 1` bar exactly as easily as a genuinely independent sibling like "beautiful"'s "b". The
diagnostic still showed `frank`/`bank` as new false positives under this version.

**Landed: a same-syllable sibling only explains a bit away when its own target is not a subset of the
checked token's own target - multi-key or not.** `explained_elsewhere` now takes the checked token's
own target chord (`own_target`) and, only for a same-syllable candidate, requires `target.0 &
own_target != target.0` (the candidate is not fully contained in what's being checked) before letting
it subtract anything. This is the actual distinguishing fact between the two shapes of case: `PW` is
not a subset of `KWR` or vice versa (`beautiful`'s "b"/"y" are two independent chords that merely
happen to share one key), while `-L` *is* a subset of `-PL` and `-BG` *is* a subset of `-PBG` (`film`'s
"l" and `frank`'s "k" are entirely folded inside their sibling's own chord by Plover's own convention,
never a separate, competing sound). A genuinely *other syllable's* target keeps the old, unrestricted
rule exactly as before the subset check exists only for the same-syllable case: `captain`'s own real
case still needs its first syllable's single-key coda "p" (`-P`, itself a literal subset of the dropped
last syllable's `-PB`) to explain away that very `P`, and cross-syllable sounds are never folded into
each other the way same-syllable tokens can be. `rules::tests::
a_sibling_token_folded_entirely_into_a_bigger_ones_chord_never_explains_it_away` pins the `film`/`frank`
case down directly so it can't silently regress again; `rules::tests::
beautifuls_cross_syllable_and_sibling_token_false_flags_are_both_fixed` (renamed from the previous
entry's own test, which this fix turns fully green) confirms `beautiful`'s own gold brief now clears
`matches_real_consonants` entirely, both tokens.

**Real impact, measured the same careful way as the entry above, including the same trap: one file
reverted to `HEAD`, built, restored, built again, diffed directly, with a `sha256sum` of `src/rules.rs`
checked immediately before and after every build this time** (a first pass at this exact comparison
silently compared the fixed `rules.rs` against itself, because a revert command was rejected outright
by the sandbox and the rejection was missed - caught only because the resulting "zero words changed"
read as suspiciously total for a fix this real, and the hash check that followed proved the "before"
build had never actually run the reverted code at all). With that fixed: **170 of 60,310 distinct
words land on a different stroke set** - far narrower than the previous entry's 3,739, exactly as
expected for a fix scoped to the much rarer case of a multi-token onset/coda cluster sharing a key
within one syllable, rather than any cross-syllable overlap. One cleanly-verified example: `lunch` used
to deploy `HRUBS` - not Plover's own listed brief (`HRUPBS`), not Lapwing's, not lyk's own rules
reading (`HRUFRPB`), a `compose_backup` composition that used to slip past the old, buggy check and
then out-cost the real brief by one key; it now correctly deploys `HRUPBS`, Plover's own real brief,
once the composition that used to beat it on cost stopped being legal. Total distinct word count drops
by exactly 2 (60,310 → 60,308), entirely from phrase-briefing's own documented cascade (two entries
above), not lost coverage: 7 phrase entries that fired before no longer do (`different from`,
`much for`, `output of`, `the purpose`, `to launch`, `up your`, `view the`) because the single-stroke
primaries they merged changed shape, while 5 new ones fire instead (`are different`, `bunch of`,
`in different`, `purpose of`, `two different`).

**Every headline number this project tracks moves in lyk's favor or stays flat - a small, clean win,
not the previous entry's deliberate correctness-for-speed tradeoff.** `cargo run --release -- score
--check-readme`: 1-syllable Keys/Stroke (Lyk) drops from 5.57 to 5.56; every other syllable tier and
the full frequency-weighted table are unchanged to two decimals. `dump_stray_fragment_leftovers`:
Category B (stray leftover) drops from 2,950 words (5.159% of words, 5.890% of weighted typing) to
2,945 words (5.150%, 5.865%) - a small, real improvement over the already-fixed baseline the entry
above left behind. Full suite: 65 passing (one new test added, none removed), `cargo clippy --release
--all-targets` unchanged at 85 warnings before and after (independently re-verified). Neither
`quote_corpus` threshold needed
recalibrating - both still pass against their existing numbers untouched. The two reverted false starts
documented above are exactly why this took three attempts, not one: the prior entry's own warning that
a sibling-token fix "should be assumed to have at least as broad a reach" as the cross-syllable fix was
correct, and the only way to find the version that doesn't trade one false positive for another was to
measure each attempt against the real dictionary and the real diagnostic, not reason about it in the
abstract.

**`Origin::Alternate` actually never competes with the primary now, plus a curated heteronym fix
(`lead`).** While reviewing a live typing session, `lead` deployed `HRED` (the metal/short-e sense)
even though Plover's and Lapwing's own gold dictionaries only ever list the guide/long-e sense
(`HRAED`/`HRAOED`) for that spelling. Tracing it down found two separate root causes in
`src/generate.rs`. **Cause 1**: `enumerate_candidates`'s rules-derived candidate always comes from
`prons.first()`, whichever pronunciation CMUdict happens to list first, with zero sense-awareness -
CMUdict lists `lead L EH1 D` (metal) before `lead(2) L IY1 D` (guide), so the rarer sense wins the
cheap candidate purely by listing order. **Cause 2, the more serious one**: `Origin::Alternate`
(added by `generate()` for a word's non-dominant pronunciation) carried its own doc comment
claiming it "never competes with the primary" - but `cheapest()` and the backup-composition pass's
own local `word_outline` index both folded every entry for a word by raw `(len, keys)`, ignoring
`Origin` entirely except to exclude `Suffix`. An `Alternate` entry could silently outrank a word's
real primary in `cheapest()`'s own output - exactly what `explain`, the score table, and backup
composition all read. The claimed safety property was false downstream of where it was supposed to
hold, and meant a literal `[word]` brief override alone wasn't reliable protection either, since the
`Alternate` loop has no awareness of overrides.

**Fix**: one shared helper, `best_entry_per_word` (`src/generate.rs`), used by both `cheapest()` and
the backup pass's `word_outline` construction, adding exactly one sort tier ahead of `(len, keys)`:
an `Origin::Alternate` entry can never win against any other origin for the same word on raw cost
alone. A no-op for the vast majority of words with no `Alternate` entry at all (the tuple reduces to
the original comparison). `Short`/`Backup` origins are unaffected - both stay in the same
"non-Alternate" tier as primaries, so `primary_single_strokes`'s existing reliance on `Short`/
`Backup` legitimately beating a primary on cost is untouched. Regression guard:
`quality::an_alternate_pronunciation_entry_never_outranks_its_word_own_primary_in_cheapest`, guarded
to only be meaningful once an `Alternate` entry genuinely exists in the real dictionary.

**Real impact, measured the careful way this log's own earlier entries warned to use - one file
reverted to `HEAD`, built, restored, built again, diffed by word, with `sha256sum` checked
immediately before and after every build.** 22 of 60,308 distinct words land on a different stroke
set - small and structural, as expected for a fix scoped to the narrow case of a backup-composed
stem losing to a cheaper `Alternate` entry it should never have had to compete with at all (examples:
`craftsmen`, `friendlier`, `unfriendly`, `presented`, `tantalizing` - all backup-composition stems
that now build on the word's real primary instead of an alternate pronunciation's outline). Total
distinct word count unchanged (60,308 → 60,308). `cargo run --release -- score --check-readme`: a
small, real, *worse*-direction move, not an improvement - 2-syllable Keys/Stroke (Lyk) rises from
5.60 to 5.61, 3-syllable from 5.24 to 5.25, the frequency-weighted 2-syllable row from 4.75 to 4.76;
every other row unchanged to two decimals. This is the honest cost of correctness here: the
backup-composition stems affected now build on a word's real (often slightly longer) primary instead
of the shorter `Alternate` outline that used to leak through. README.md's score and usage tables
updated to match. Full suite: 66 passing (one new test added, none removed), `cargo clippy --release
--all-targets` unchanged (no new warnings; the existing ~85 are all pre-existing pedantic/nursery
lints unrelated to this change).

**Part 2: curated heteronym overrides (`rules/briefs.toml`).** With Part 1 landed, 25 classic English
heteronyms (more than one CMUdict pronunciation that changes *meaning*, not just accent) were
checked one at a time: `cargo run --release -- explain <word>`, comparing `deployed` against what
Plover's and Lapwing's own gold dictionaries (`data/dictionaries/plover-main.json`,
`lapwing-base.json`) converge on. Pinned only where `deployed` didn't already match the dominant
sense *and* both gold dictionaries actually converged on one sense's outline *and* the gold outline
was reachable without stranding another real word. That last condition cost a second candidate:
`invalid` looked identical to `lead` (deployed folds the rarer noun sense - "an invalid", a
sick/disabled person - while both gold dictionaries converge on the adjective sense, "not valid") and
was pinned the same way, to Lapwing's own `EUPB/SRALD` - but this tripped
`quality::stranded_word_count_has_not_grown_past_its_known_baseline`: a literal `[word]` override
forces *exactly one* candidate, and the `Origin::Alternate` loop deliberately skips adding an entry
for the word's *first* CMUdict pronunciation (assuming, normally correctly, that pronunciation is
already covered by the primary candidate path) - so once the brief, not that first pronunciation's
own outline, became the committed primary, the noun sense's own natural unfolded reading
(`EUPB/-FLD`/`EUFPBLD`) was left completely unclaimed, a real regression this guard exists
specifically to catch. `lead` avoids this by coincidence, not by any property of the fix: `HRED` (the
metal sense's own first-pronunciation outline) is already claimed by the unrelated word `led`, so
pinning `lead` away from it never strands anything. `invalid` was reverted and left unpinned rather
than silently bumping the stranded-word baseline.

**Pinned (1):** `lead` → `HRAED` (guide/long-e sense; gold dictionaries only ever list the guide
sense for this spelling, never the metal sense `HRED` that was deployed).

**Considered, not pinned (24), with the honest reason each:**
- `read` → already correct (`RAED`, matches both gold dictionaries exactly).
- `bow` → genuinely ambiguous: both gold dictionaries list *both* senses' outlines (`PWOE`, `PWOU`)
  as real, separate entries - no single convergent sense to pin to.
- `bass` → already correct (`PWAS`, matches both gold dictionaries' dominant/shared entry).
- `object` → not a live sense collision here: both pronunciations fold to the exact same outline in
  lyk's own rules (`OB/SKWREBGT`), and the deployed `O*B` is already one of Plover's own listed
  candidates.
- `record` → already correct (`RORD`, both gold dictionaries' first-listed entry).
- `present` → already correct (`PREPBT`, both gold dictionaries' first-listed entry).
- `content` → already correct (`KAUPBT`, both gold dictionaries' first-listed entry); also not a
  live sense collision, both pronunciations fold to the same outline in lyk's own rules.
- `desert` → judgment call: deployed already selects the dominant (noun, dry-land) sense's own
  pronunciation; the mismatch from gold's own listed text is an ordinary ending-sound rendering
  difference, not a wrong-sense pick.
- `project` → judgment call: deployed (`PROPL`) is a Backup-composed outline, not a clean
  single-pronunciation brevity derivation, so it isn't a clean apples-to-apples sense comparison
  against gold's own per-sense outlines; not confirmed as a wrong-sense pick via `explain`.
- `wind` → genuinely ambiguous: both gold dictionaries list *both* senses' outlines (`WEUPBD`,
  `WAOEUPBD`) as real, separate entries; deployed already matches both dictionaries' first-listed
  (dominant) form.
- `tear` → already correct (`TAER`); gold dictionaries never list an outline for the other (crying)
  sense at all.
- `close` → genuinely ambiguous: both gold dictionaries list *both* senses' outlines (`KHROES`,
  `KHROEZ`) as real, separate entries - a true minimal pair by voicing, both needed.
- `live` → already correct: deployed matches both gold dictionaries' plain/dominant (verb) sense;
  the adjective (long-i) sense only appears star-marked in one gold dictionary, not a clean
  convergence.
- `minute` → already correct: deployed (`PHEUP`) matches Plover's own exact shortest entry for the
  dominant (unit-of-time) sense.
- `wound` → already correct (`WOUPBD`, both gold dictionaries' first-listed entry).
- `invalid` → confirmed sense mismatch (see above), but pinning strands the noun sense's own
  natural outline - not pinned to keep the stranded-word regression guard clean.
- `does` → not a real meaning-changing heteronym: CMUdict's two listed pronunciations are full vs.
  reduced/weak-form variants of the same verb, not a different-meaning pair; deployed's short `OS`
  is a legitimate backup-composed form, not a wrong-sense pick.
- `moderate` → ordinary phonetic-rule difference, not a sense issue: the mismatch from gold is a
  different vowel-chording convention (`PHO` vs `PHA`) for the same stressed syllable, and the
  adjective/verb senses already share the same stem in lyk's own rules.
- `separate` → ordinary brevity-step cost choice, not a sense issue: the adjective and verb senses
  collapse to the identical vowelless skeleton (`S-PT`) regardless of ending, and that skeleton
  legitimately outranks the fuller form on keys.
- `advocate` → not confirmed: none of gold's own listed outlines appear among lyk's own
  rules-derived candidates at all (a different phonetic-rendering convention, not a reachable sense
  swap) - pinning would import a foreign outline, not correct a sense pick among real candidates.
- `refuse` → not confirmed: CMUdict's own pronunciations here never include the noun/garbage
  voiceless-S ending gold dictionaries use throughout: a CMUdict-coverage gap, not a wrong-sense
  pick among outlines actually reachable by lyk's own rules.
- `conflict` → already correct: deployed derives from the noun pronunciation (the dominant sense,
  "armed conflict"); gold's listed outlines are all built from the rarer verb pronunciation.
- `decrease` → real-looking but out of scope: deployed (`KRAOES`) drops the "de-" prefix entirely,
  which neither gold dictionary does and none of lyk's own rules-derived candidates do either - not
  a sense-ambiguity bug (both pronunciations' own derived forms keep the prefix), so not a
  heteronym pin; worth a separate investigation into the backup-composition path that produced it.
- `console` → not a live sense collision: both pronunciations fold to the identical outline in
  lyk's own rules; deployed's two-stroke composed form is phonetically close to and no worse than
  gold's own listed forms.

**MFA/WikiPron wired in as a real CMUdict-gap fallback, not just `report` statistics
(`src/ipa.rs`).** `data::load_mfa`/`load_wikipron` were already fetched and parsed, but
`Setup::load` only ever built `pron` from CMUdict - the two extra sources sat unused except for
`report`'s own coverage printout. The scope was re-derived, not assumed from an earlier guess of
"~300 words": of the 89,616 valid-shaped words in the top 100,000 by frequency rank, 32,182 have no
CMUdict entry at all. Most of that 32,182 is frequency-corpus noise, not real missing vocabulary -
696 are apostrophe-stripped contraction stems (`didn`, `wasn`, `'ll`), 275 are g-dropped informal
spellings (`comin`, `gettin`) the frequency list counts separately from their `-ing` form, and a
further large share is caption/subtitle-transcript artifacts (`exhales`, `indistinctly`, `chffffff`)
- but 8,174 of the 32,182 (about a quarter) have a pronunciation in MFA and/or WikiPron that
translates cleanly to ARPAbet, including real words this session's own background notes flagged as
the known gap: `hobgoblin` and `stenography` are both rescued by this (see below; `aboveground`
replaces `stenography` as `docs/spelling-mode.md`'s and the relevant tests' own no-pronunciation
example, since `stenography` no longer qualifies).

`src/ipa.rs` is the translation table: the base ARPAbet↔IPA correspondence is the standard one
(Wikipedia's ARPABET article, itself citing the usual speech-processing references), cross-checked
against `cmudict.phones`' own exact 39 symbols so the output alphabet is always one
`rules/plover.toml` already understands - CMUdict never uses ARPAbet's extended symbols (`DX`,
`NX`, `Q`, `WH`, `AX`, `IX`, `UX`), so this table doesn't either; a flap, nasalized flap, or glottal
stop is spelled as its underlying `T`/`D`/`N`, exactly as CMUdict itself always does. MFA's and
WikiPron's own IPA conventions were checked directly against the real downloaded files, not
assumed, and turned out to be two different conventions, not one: MFA writes each diphthong as one
token (`aw`, `ej`) and marks aspiration/palatalization with modifier letters; WikiPron splits a
diphthong across two adjacent tokens instead (`b a ʊ t` for "bout") and inconsistently marks the
offglide with a diacritic or not. Any IPA symbol or cluster the table doesn't recognise makes the
whole pronunciation variant translate to `None` rather than guess - confirmed necessary by sampling
WikiPron directly: its "us broad" file is considerably noisier than its name suggests (240 distinct
phone symbols actually appear in it, many narrow or dialectal; "bird" alone has eleven wildly
different transcriptions on file, several not General American at all, e.g. `b eː d` with no rhotic
vowel whatsoever). **MFA is preferred over WikiPron whenever a word has a usable pronunciation in
both** (`data::fallback_pronunciations`), precisely because of that gap in reliability.

**Neither source marks lexical stress at all** - confirmed directly, not assumed: zero `ˈ`/`ˌ`
characters anywhere in either real downloaded file (`english_us_mfa.dict`,
`wikipron_us_broad.tsv`), yet `Rules::syllables` only recognises a token as a vowel at all when it
ends in a stress digit. With no signal to translate, `ipa::translate` assigns the crudest
defensible default instead of guessing per-word: the first vowel is primary stress, every other
vowel unstressed. This matches English's common trochaic (first-syllable-stressed) pattern often
enough to be useful (`hobgoblin` → `HOB/TKPWOBL/-PB`, genuinely plausible) but is frequently wrong
for a word stressed later (`began`, `suppose`) - a known, documented limitation of translating
stress-blind source data, not a bug to chase further without a better source.

**Real impact, measured with both builds verified clean** (changed files copied aside, reverted to
`HEAD` with each hash confirmed to differ from the backup before the "before" build, restored with
each hash confirmed to match the backup exactly before the "after" build, both `out/lyk.json`s
diffed by word with a `python3 -I` script - not the same code built against itself twice, the
mistake this exact kind of measurement made earlier this session). `build`'s default
(`common = 100,000`): entries written rose from 109,481 to 122,496 (+13,015); "words the rules
could not place" rose from 303 to 447 (+144) - expected, not a regression: this count only tracks
words that *have* a pronunciation but no candidate outline fits it, and a word with zero
pronunciation was never counted in it before, so handing more words a pronunciation can only grow
it, never shrink it. 7,997 words that had zero entry in the dictionary before (not spelled, simply
absent - `generate::ranked_words` requires a pronunciation to be considered at all) now have one.
Side effects of adding that much vocabulary to one global collision-resolution pass, same category
of churn any vocabulary-expanding change causes here, not specific to this one: 2,838 already-placed
words landed on a different outline set (a new competitor can still win a shorter stroke a CMUdict
word's own `pron` entry was never touched for - `pron.entry(word).or_insert(..)` leaves every
CMUdict-covered word's *pronunciation* byte-for-byte untouched, confirmed directly, but the
*generated dictionary*'s collision outcomes are a separate, always-shiftable thing); 100 phrase
entries and 12 single real words (all pre-existing CMUdict words, e.g. `aprile`, `boe`, `korn`) lost
their prior outline to a new competitor entirely. The stranded-word count stayed at its 0 baseline
(`quality::stranded_word_count_has_not_grown_past_its_known_baseline` still passes) and the
contested-set share stayed under `quality::CONTESTED_SHARE_MAX`, so neither quality guard moved.
README's score/usage/syllable-share tables shifted by a point or two (re-run via
`score --check-readme` and pasted in, not hand-typed); the single overall weighted number did not
move (it's dominated by the few thousand most common words, which this fallback barely touches).

**Honest read on quality: worth shipping, not without caveats.** Spot-checking the newly-rescued
words (`cargo run -- explain <word>` on a sample) shows plausible, usually-correct-looking outlines
for ordinary words and compounds (`hobgoblin` → `HOB/TKPWOBL/-PB`, `stenography` → `STOPB/A/TKPWRO/
TPEU`), but the stress heuristic above is a real, acknowledged weak point for anything not
first-syllable-stressed, and WikiPron-sourced entries in particular inherit whatever dialectal
variant Wiktionary happened to list first for a word MFA didn't have. This ships as a genuine
fallback, never touching a CMUdict-covered word, with a regression guard
(`quality::the_ipa_fallback_rescues_a_real_minimum_of_cmudict_gap_words`) - the alternative, a
letter-spelled word that is at least honest about not knowing the word, remains exactly as
available as before for anything this fallback still can't translate (24,008 of the original
32,182 have no entry in MFA or WikiPron either, and fall through to spelling mode exactly as they
always did).

**Phrase-briefing can now reach a multi-stroke "host" word's first stroke, not just
both-single-stroke pairs.** A read-only research pass this session found the first version of
[phrase-briefing](phrases.md)'s own "multi-stroke component words" exclusion overly cautious: this
project already had real, shipped, tested precedent for exactly the pattern it worried about -
`compose_backup`'s own direction (b) ("fold a leading consonant onto a placed word's first stroke")
already merges a fragment into `word_outline[stem][0]` - a stem's outline of *any* length - and
leaves every later stroke, join bits included, completely untouched. `word_outline` was never
restricted to single-stroke stems to begin with. The only thing `compose_backup` does that doesn't
apply here is re-validating `matches_real_consonants` against a target word's own phonemes after
merging - irrelevant for a phrase entry, whose `word` field is two words' text with no
phonetic-coherence claim to protect.

Implemented as `generate::phrase_candidate_outline`/`merge_into_host_first_stroke`: a bigram
`(w1, w2)` is now also eligible when one word (the "filler") has a single-stroke primary and the
other (the "host") has a primary of *any* length - the filler's whole primary OR's into the host's
own first stroke only, the host's later strokes carried through byte for byte. Both directions
(filler-then-host and host-then-filler) are supported - measured, not assumed, to matter about
equally (88 vs. 108 newly-eligible-and-free bigrams at `PHRASE_TOP_N = 10,000`, 190 net new after
deduplication; supporting only one direction would have left roughly half the real yield on the
table). `enumerate_phrase_candidates`/`arbitrate_phrase_round`/the commit loop in `generate()` and
`quote::phrase_map`/`total_cost_with_phrases` all already operated on a full outline (`Vec<Stroke>`)
or used `outline.len()`/`generate::keys(outline)` generically rather than assuming one stroke, so
`quote.rs` needed no changes at all - confirmed by reading both functions directly, not assumed.
`generate::single_stroke_stems`'s explicit `Origin::Phrase` exclusion stays load-bearing: its own
`[stroke] => ...` length-one match would, on its own, already exclude a *multi*-stroke phrase entry,
but the original both-single-stroke phrase entries (still the large majority) are exactly one stroke
long, so the length check alone would not have excluded those - the origin filter is still what
protects the plugin fallback from reading `"of the"` back as some unrelated word's own text.

**Real impact, measured with both builds verified clean** (`src/generate.rs` reverted to `HEAD` with
its hash confirmed to match `HEAD`'s own content before the "before" build, restored with its hash
confirmed to match the working copy exactly before the "after" build, both `out/lyk.json`s diffed by
word with a `python3 -I` script). `build`'s default (`common = 100,000`): entries written rose from
122,496 to 122,686 (+190), every one of the 190 a new phrase entry with a multi-stroke outline
(confirmed by inspecting the diff directly - e.g. `"a working"` → `WAORBG/+-G`, `"accompanied by"` →
`PWAEU/+K-PD`, `"anniversary of"` → `AFPB/+SRER/+SAER`); **zero existing entries changed or were
lost** (0 removed, 0 changed) - strictly additive, exactly as the mechanism's own design predicts
(a brand-new, previously-unclaimed outline text per hit, never competing with anything already
placed). At `PHRASE_TOP_N = 10,000`, the both-single-stroke-only rule alone commits 3,034 real
entries (down from the figure in `docs/phrases.md`'s own original measurement, purely from the
unrelated MFA/WikiPron vocabulary expansion two entries above - not from this change); allowing a
multi-stroke host on either side adds the 190 above, for 3,224 total.

`quote_corpus`'s phrase-aware benchmark, before vs. after this change specifically (same
revert/restore/hash-check methodology): on the hand-picked 103-passage corpus, phrase hits rose from
102 to 103, full-coverage strokes-with-phrases from 1,144 to 1,143 against an unchanged 1,246
word-by-word baseline (one additional real stroke saved), keys-with-phrases unchanged at 4,333 both
times. On the larger, 416-passage extracted corpus, phrase hits rose from 479 to 483,
strokes-with-phrases from 5,922 to 5,918 against an unchanged 6,401 word-by-word baseline (four more
strokes saved), while keys-with-phrases went from 4 keys worse than word-by-word (22,311 vs. 22,307)
to 8 keys worse (22,315 vs. 22,307) - the same already-documented `sit`/`ST`-style second-order
effect firing a few more times, not a new problem. Neither `quote_corpus` threshold needed
recalibrating - both still pass unchanged. Full suite: 75 passing/5 ignored before this change, 78
passing/6 ignored after (4 new tests added, none removed: 3 regular plus the new `#[ignore]`d
`dump_multistroke_host_phrase_yield` diagnostic). `cargo clippy --release --all-targets` unchanged at
117 warnings before and after (one pre-existing "function has too many lines" count ticked up by
exactly one line, no new warning categories). `cargo run --release -- score --check-readme` still
matches every table.

**Honest read: a small, real win, not a second v1 - shipped anyway.** The newly-eligible
multi-stroke-host population is a real but modest slice of the whole mechanism (190 of 3,224 total
committed entries, 6.3%), consistent with this project's own backup-component precedent (92 words
with a multi-stroke primary and a single-stroke `Backup` entry, which only added 7-9 phrase entries
when tried) predicting a "low hundreds at best" yield before this was built. `PHRASE_TOP_N` was left
at 10,000 rather than raised to chase a larger multi-stroke-host yield specifically - the risk this
change turned out not to carry (see above) means there is no urgency to decide that separately from
whatever eventually motivates raising the threshold for the mechanism as a whole.

**`lookup` now says plainly when its answer isn't actually deployed (`WordLookup::lyk_deployed`,
`src/reverse.rs`).** A much earlier entry above (`lookup`/`explain` now read the real dictionary,
`62a2dae`) fixed `lookup` to prefer the real, generated dictionary over a raw rules-only candidate,
"falling back to the raw candidate only for a word that never made it into the generated dictionary
at all" - a deliberate, documented fallback, not a bug. What that fix left unfinished: the fallback
and the real answer printed identically, with nothing to tell them apart. `explain` already solved
exactly this split for its own two views (`ours` vs. `deployed`, same entry) - `lookup` never got the
equivalent. Surfaced by a live report that read as "stenography has no proper reading" when the real
problem was narrower: the word has a real phonetic outline from this session's own IPA fallback, it
simply isn't assigned a slot in a dictionary built with the default `--common 100,000` (its real
frequency rank is past that cutoff) - `lookup` showed the real reading with no indication it wasn't
live, which is precisely the "tool itself is lying" failure mode the `62a2dae` entry already names.

Fixed the same way: `WordLookup` gained `lyk_deployed: bool`, `true` only when `dictionary` (the
real `generate()` + `cheapest()` output) has the word, `false` for either fallback tier (the raw
rules candidate, or spelling mode) - both tiers still show `lyk` (a real, typeable reading is useful
even when it isn't the word's own assigned slot today), but `run_lookup`'s own printout now labels it
plainly: `lyk (not deployed - rules' own reading)` instead of a bare `lyk` that looks identical to a
real hit. New test: `reverse::tests::lyk_deployed_tells_a_real_dictionary_hit_from_every_fallback_
tier`, alongside the existing spelling-mode test's own new assertion that `lyk_deployed` is `false`
there too. **If `lyk_deployed` is ever dropped from the printed label again**, this exact confusion
comes back - a caller cannot infer "is this real" from `lyk.is_some()` alone, since every fallback
tier also returns `Some`.

**The ergonomics model was rebuilt a second time, from real keyboard geometry and two literature
tables instead of one (`src/ergonomics.rs`).** The kinematics-revision model (the entry above,
`0275f20`) fixed the finger-weighting research but kept its predecessor's physical assumption: every
key is one of two discrete categories, "top" or "bottom," and two fingers "transition" only when
their categories disagree. Three concrete problems with that, surfaced by direct user review of the
model, not found by any test (the dictionary-ceiling test has no way to catch a wrong *shape*, only
a wrong *scale*):

1. **Two keys in the same category can be different distances.** The right pinky's stretch pair
   (`D`/`Z`) was already taxed extra for being a further reach - but in the row-transition math
   itself, `D` (top + a lateral key further out) and a plain top-row key on a *different* finger
   (e.g. the ring's `L`) both read as plain "top," so a chord asking the ring to reach `L` while the
   pinky reaches `D` scored **zero** transition cost, identical to doing nothing unusual at all. The
   model was, in effect, treating the pinky's stretch key as reachable from the same physical place
   as everyone else's plain top key.
2. **`*` was scored as free, unconditionally**, by being stripped out of every stroke's bits before
   any scoring ran at all (`let bits = stroke.0 & !(... | Stroke::STAR)`). Confirmed directly with
   the user: `*` is always struck by the right index via `H` or `Y` - a real key, on a real finger,
   that can double-load against that finger's own `F`/`R2` pair - and the model priced it at exactly
   nothing regardless.
3. **One coupling table was asked to describe two different things.** Häger-Ross & Schieber (the
   same paper the kinematics revision already cited) measured two separate indices per finger: how
   independently it can move *to its own target* (Individuation Index) and how still it can stay
   *while its neighbors move* (Stationarity Index). The previous revision used `1 - II` for both the
   transition cost (two fingers each demanding a target - the right use of `II`) and the gap cost (a
   finger that must stay out of the way - the thing `SI` actually measures), because only `II` had
   been pulled from the paper.

**Fixed by replacing the binary row model with a continuous one, grounded in the keyboard `keymux`
actually presses, not a dedicated stenotype board.** Confirmed against
`~/.config/keymux/config.ron`'s `steno` layer and its default `qwerty.ron`: every key reduces to a
`(vertical, lateral)` reach vector, each axis 0 (the finger's own row) or 1 (one key away) - home
row `(0, 0)`, top row `(1, 0)`, a lateral-only stretch `(0, 1)`, top-plus-lateral `(1, 1)`. The left
pinky's column is confirmed by the user's own one layout override (`"+": Key(KC_Q)`, directly above
`S-`'s `A`) to be exactly what the model already assumed: `S-` has no top position of its own. The
right pinky's stretch pair (`D`/`Z`, one key further right of `T-`/`S-` on the same two rows) and
the right index's `*` (confirmed by the user to always be `H`/`Y` - never the left hand's `T`/`G`
alternates - landing one key left of the index's own `F`/`R2`) both get the same `(1, 1)`-shaped
treatment: a real further reach on the same finger, folded in as a wildcard that fills whichever of
`F`/`R2`'s rows isn't already in use (so `*` plus `F` together cost no more than the same-finger
double presses `TK`/`PW` already cost nothing extra for), defaulting to its cheaper option (`H`)
when `*` is struck alone, since a free choice always takes the cheaper key.

Two coupling tables replace the one, each from the real Häger-Ross & Schieber numbers (self-paced,
averaged across the paper's own left/right columns, `1 − index`, ×1000 for clean integers) instead
of one borrowed for both jobs:

| Digit | `TRANS` (`1 − II`) | `GAP` (`1 − SI`) |
|---|---|---|
| Index | 22 | 30 |
| Middle | 64 | 67 |
| Ring | 98 | 94 |
| Little | 56 | 57 |

Using the deficit (`1 - index`) rather than the raw index directly also fixes an overcorrection the
previous revision made for a defensible-sounding but wrong reason: it capped its finger-weight
spread under 2x "per the research's own caution against overfitting an ~8%-spread proxy metric,"
treating the *raw* individuation index (0.90-0.98, an genuinely ~8% range) as the thing with limited
spread. The deficit from 1.0 is the physically meaningful quantity, and its spread is much wider -
ring's `TRANS` weight is ~4.5x index's here, not ~1.8x.

The cost itself, per hand, in physical order (pinky to index or its mirror), `active` meaning "at
least one of this finger's keys is held":

- **Transition cost**: for every pair of *consecutively active* fingers (a gap between them is
  costed separately, not skipped silently), `(Δvertical² + Δlateral²) * (TRANS[i] + TRANS[j])`
  between their reach vectors - the direct fix for problem 1 above: two fingers at the *same* reach
  vector (a plain top-row key next to another plain top-row key) correctly cost nothing, because
  moving together to the same relative place is a coordinated motion, not a conflicting one; two
  fingers whose vectors actually differ (a plain top-row key next to a lateral stretch) now
  correctly cost something, because they really are reaching to different places, even though the
  old binary model's "top"/"bottom" labels couldn't tell them apart. Squaring each axis's difference
  makes the cost convex, so a chord asking two already-poorly-coupled fingers to each reach further
  costs much more than twice as much as asking them to reach a little.
- **Engagement cost**: once two or more fingers on a hand are active at once (exempting any
  single-finger stroke, including a same-finger double, which still costs nothing), each active
  finger also costs `(vertical + lateral) * TRANS[finger]` on its own - coordinating several
  simultaneously-moving fingers has a real cost even when they agree on where to go, which the
  transition term alone (zero for agreeing fingers, by design) can't capture by itself.
- **Gap cost**: unchanged in shape from the previous revision, now sourced from `GAP` (`1 - SI`)
  instead of `TRANS` - the direct fix for problem 3.
- **Pinky tax**: kept small and flat, re-confirmed as a leverage/strength tax rather than an
  independence one (the data already said the pinky isn't the least independent digit); no longer
  doubled for `D`/`Z` specifically, since their extra distance is now priced into the reach vector
  itself and doubling on top of that would double-count it.

Verified directly against the ordering the user built up by hand across the review, via the new
`cargo run -- ergonomics` tool (see below): `-LT` (159) < `-LD` (369) < `-RLD` (556) < `*LD` (698) -
monotonic for the exact reason given (progressively more simultaneous, axis-mismatched reach on
coupled fingers), not a coincidence of which row label a key happened to get. `SKPH` (253) < `STWH`
(527) still holds, now for the same underlying reason (`STWH` has three nonzero-distance adjacent
pairs to `SKPH`'s one) rather than a hand-counted "number of mismatches." The worst *possible* single
stroke (every key on the board, including `*`, pressed at once - never a real outline) scores 928,
still comfortably under `KEY_WEIGHT` (1,000): ergonomics still cannot flip a real stroke-count or
key-count difference for any outline, however extreme, matching `candidate_cost`'s documented
lexicographic guarantee.

Dictionary-wide, under the new scale (`lyk`'s real `build` output, `--common 100,000`): top-1,000
average 136.96 (up roughly 14x from the previous revision's own top-1,000 average of 9.99, as
expected - the whole scale changed, not just the relative ordering), 1,000-10,000 average 237.15,
10,000+ average 277.27. `BAD_SCORE` moved to 550 (~4x the new top-1,000 average, the same ratio the
previous revision's own cutoff - 40, ~4x its 9.99 - used, not a number carried over unscaled); at
that cutoff the real "bad" share is 1.02% / 6.37% / 11.51% by band, and the three ceilings
(`avg_ceiling` 150.0 / 250.0 / 290.0, `bad_pct_ceiling` 5.0 / 12.0 / 18.0) sit a little above each of
those real, measured numbers - not loosened or guessed.

**New: `cargo run -- ergonomics <outline-or-word>`, a real inspection tool, not just a number.**
Previously the only way to see *why* a stroke scored what it did was to read the source and do the
arithmetic by hand. `ergonomics` scores a raw outline directly with no dictionary build needed (the
fast path for just trying a chord shape), or looks a word up against the real generated dictionary's
own chosen outline first (the same lookup `lookup`/`resolve` already use, so what's explained is the
real, deployed stroke) - and prints every term `weighted` adds: which finger reaches where (as a
reach vector), which adjacent pair costs a transition and how much, which finger is a gap, the
pinky tax, and the running total, ending in the exact number `score`/`build` would have used
silently.

**One real regression this retuning caused, found by the full test suite and fixed by restoring a
single-word override, not by touching the model again.** Retuning any tie-break function can shift
which bidder wins a contested short text in the solver's global, frequency-weighted assignment - an
expected, already-documented risk (see the kinematics-revision entry above). This time it actually
fired: `which`'s own candidate pool still ranks its 2-key `KH` below only `K` (`can`) and `EU` (`I`)
- both correctly won on raw frequency, unrelated to this change - but the real solve started
handing `KH` itself to `charge` instead (a genuine Plover-style collision: `charge` lists `KH` as a
candidate too), dropping `which` to the 3-key `WEU` and failing
`the_acceptance_gate_reproduces_or_beats_every_removed_override`. Confirmed directly
(`cargo run -- lookup which`/`lookup charge`, pre- vs. post-revision binaries): `which` held `KH`
and `charge` used its own full `KHARPBLG` before this revision. Importantly, `charge`'s own
`candidate_cost` for `KH` did not change - ergonomics(`KH`) is one fixed number, charged identically
whoever bids for it - so this is the *global* assignment shifting because other words' costs moved
elsewhere in the same solve, not a `which`- or `charge`-specific finding. Fixed the same way the
pre-existing four ergonomics-motivated overrides in `rules/briefs.toml` already are: `which = "KH"`
re-added (see its own comment there), `which` moved out of `generate.rs`'s
`OVERRIDDEN_WORDS` acceptance-gate list (17 words remain, not 18 - it is a live override again, not
a removed one). That one fix also cleared the only other failure this revision caused
(`quote_corpus::lyk_beats_plover_and_lapwing_across_a_hundred_unpicked_passages`'s Lapwing-keys
margin, 3.0% vs. a 2.8% ceiling - `which` is common enough to appear in the 103-passage corpus) -
confirming both failures traced to the exact same root cause rather than being two separate
problems. README.md's score table also moved by this (one word's key count changed): re-synced via
`cargo run --release -- score --check-readme`.

**If this gets reverted to a binary top/bottom row model "for simplicity," problems 1-3 above all
come back**, including the specific bug that started this revision: two fingers that differ in
reach can share a row label and silently score zero.

**`quote`'s own "— keys —" totals had the exact already-fixed `quote_corpus` asymmetry bug, still
live (`src/quote.rs`).** `quote_corpus::Stats` was split into `total_keys_lyk_vs_plover`/
`_vs_lapwing` specifically because summing lyk's keys over every word it resolves, while summing
each other theory's keys only over words *it* has an entry for, silently charges lyk for words
neither gold dictionary knows without ever charging the other side - see that entry above. `quote`
(the live, single-passage command) shares `rows_for`/`cost` with `quote_corpus` but had never
received the fix itself: its totals loop summed all three columns independently, each skipping only
its own "-" rows. Caught live by the user running `cargo run --release -- quote` on a real quote
containing "devils" (no entry in either gold dictionary): lyk paid "devils"'s real 6 keys while
Plover and Lapwing paid nothing for it, so the printed totals (32/30/33) made lyk look worse than
Plover on that quote when the fair, shared-vocabulary comparison would have shown lyk strictly
ahead (26 vs. 30). Fixed the same way `quote_corpus` already is: `lyk_vs_plover`/`plover_total` and
`lyk_vs_lapwing`/`lapwing_total` only grow when *both* sides of that one comparison have an entry,
printed as "keys (shared vocabulary only, fair comparison)", plus a separate, clearly-labeled
`lyk_full` full-coverage number - never pooled into the fair comparison, mirroring
`quote_corpus`'s own `total_keys_lyk` vs. `_vs_plover`/`_vs_lapwing` split. **If `quote` or any
future command built on `rows_for`/`cost` ever sums a theory's keys without gating on every other
column's `Some`-ness in the same comparison, this exact bug is back** - `cost(text) == None` means
"no real cost exists for this theory on this word," not "zero."

**Follow-up to the ergonomics revision: the ~51 common-word outline changes it caused in the global
solve are correct, not regressions - verified, not just asserted.** The revision above shifted which
word wins certain contested short outlines (the same mechanism that broke `which`). Measuring the
top 10,000 words by frequency found 37 that got measurably more expensive and 29 that got cheaper,
net +17 keys - on its face a worse-looking list. But `generate.rs`'s matching
(`edge_cost = count[word] * candidate_cost(outline)`, solved exactly by min-cost flow per connected
component) is a **proven global optimum** for the project's own headline metric, keys-per-word
weighted by frequency - not a proxy for it. Tracing individual "losses" in that 37-word list showed
several are links in longer reshuffling chains, not isolated two-word swaps: `canada` takes `K-D`
from `custody`, which in turn takes `K-SD` from `countryside`; `sister` takes `S-FR` from `server`,
which takes `SR-FR` from `survivor`. In both chains the *most frequent* word of the group correctly
ends up on the cheapest slot - a plain pairwise rank check on the middle link alone would have
flagged it backwards. **Decision: pin nothing from this list.** Doing so would deliberately move
the dictionary away from the solver's already-optimal assignment. The only aggregate number this
whole revision actually moved in README.md was 1-syllable Keys/Stroke (Lyk), `5.55 -> 5.56` - a
0.18% wash in exchange for fixing three real conceptual scoring bugs. A few of the 37 turned out to
be unrelated data-quality quirks surfaced along the way, not ergonomics regressions at all: `lets`
vs. `let's` double-count because the frequency corpus strips apostrophes and conflates them;
`chess`/"ches" and `sleeps`/"vheeps" are phonetic-fallback or labeling artifacts, not real
collisions. None of these were touched here - flagged for whoever next works on the frequency
corpus or phonetic fallback, not an ergonomics-model concern.

**Same follow-up, re-verifying (not just re-scoring) the four pre-existing ergonomics overrides.**
`against`, `protect`, `perhaps`, `govern` had their comments' cited scores refreshed to the new
scale when the model was rebuilt, but nobody had re-checked whether a *different* candidate now
beats the pinned one. Re-ran `dump_natural_candidates_for_the_override_words`
(`src/generate.rs`, `#[ignore]`d) with these four words added to its list (kept there permanently -
it's the one place that documents and re-checks every ergonomics-motivated override's full candidate
pool). `against`'s pin already matches its own cheapest candidate (no-op by design - it only
resolves a within-dictionary collision risk, not an ergonomics trade). `protect` and `govern`
confirmed still optimal at their chosen key-count tier. **`perhaps` had a real, free improvement
sitting in its own candidate list**: the pinned `PRAPGS` (score 381, 6 keys) is beaten by `PRAPTS`
(score 375, 6 keys) - same extra key spent over the natural `PRAPS`, but ending in the right
pinky's `T`/`S` roll already deployed elsewhere (`lets` -> `HRETS`) instead of a second transition.
Confirmed `PRAPTS` was unclaimed in the real dictionary (`resolve PRAPTS` -> "not in the dictionary")
before repinning. `rules/briefs.toml`'s `perhaps` entry now reads `PRAPTS`, comment updated.

**New candidate source: `-S`-for-`-Z` coda alternates (`enumerate_candidates`'s source 6,
`Origin::Voicing`), replacing a one-word `girls` pin with a systemic fix.** Investigating why
`girls` strokes as `TKPWERLZ` (voiced `/z/`, phonetically accurate) instead of the more intuitive
`-S` found a real structural gap, not a bad outline: the brevity-shortening pass only ever
re-derives a candidate from a word's own sound sequence (`Origin::Rules`-style), never from an
opaque `Origin::Brief` string, so a gold brief's own `-S`-ending text (Plover's `TKPWEURLS` for
`girls`) never gets a shortened counterpart able to compete at the same stroke length as the
phonetic `-Z` form's own shortened 8-key reading. `girls` never had a bad definition - the `-S`
reading simply never got a turn at that length. `rules/suffixes.toml` already treats `+-S` and
`+-Z` as the same suffix (`"s"`) for standalone-continuation interpretation, but only in the
reverse/interpretation direction; this had no forward-generation counterpart. Fixed by adding a
candidate source, not by re-deriving sound: `voicing_alternates` (`src/generate.rs`) scans every
candidate `enumerate_candidates` already built for a word whose own spelling ends in a literal `s`
(words spelled with `z`/`zz` - `buzz`, `quiz`, `jazz` - never qualify, since they can't also end in
`s`), and for each one whose last stroke's coda is a voiced `-Z`, pushes that same candidate again
with the `-Z` respelled `-S`. This is the same spelling-over-sound safety call already on record for
the `-ism`/`-ify` match (above): trust the word's own letters, don't re-derive. The new candidates
get a dedicated `Origin::Voicing`, not `Origin::Alternate` - `Alternate` is deliberately excluded
from ever winning a word's primary slot (`best_entry_per_word`'s own doc: "never competes with the
primary"), which would have silently made this whole fix a no-op. `Voicing` competes on equal
footing with every other source, exactly as intended: cost decides, not a blanket preference for
either letter.

**Measured, not guessed, on the real ~100,000-word build (`cargo run --release -- build`, origin
tally in its own output).** 3,932 words' primary flipped from a `-Z`-ending candidate to the
cheaper `-S`-ending `Voicing` alternate - a real, dictionary-wide effect, not a one-word patch.
`girls` itself is *not* among them: its own 8-key `-Z` form still measures cheaper by ergonomics
than the `-S` respelling, so it correctly keeps `TKPWERLZ` - this fix lets cost decide per word,
it does not uniformly prefer `-S`. `abhors` is a word that does flip (`PWHORZ` -> `PWHORS`, 134
cost units cheaper). Side effects, all measured: words the rules could not place dropped slightly
(447 -> 445 - two words gained a usable candidate they didn't have before); words stranded on a
worse outline than their own stayed at 0; the contested set after fixed-point peeling grew from
16,114/122,651 (13.1%) to 17,060/123,692 (13.8%), still well inside
`the_contested_set_after_peeling_stays_a_minority_of_the_dictionary`'s 35% ceiling; total dictionary
entries grew by 1,041 (122,651 -> 123,692), almost entirely the 3,932 new primaries themselves
plus small, expected downstream ripples in `Backup`/`Short(Fold)`/`Short(Lead)` bonus entries built
from a changed stem; phrase entries dropped by 60 of 3,216 (~1.9%), a handful of bigrams whose two
single-stroke stems' key-bitmasks stopped - or started - overlapping once one side's primary
respelled its own coda. None of these tripped any existing quality test or acceptance-gate check.
One test's own expectation changed for the better:
`six_of_the_fragment_check_overrides_reproduce_exactly_in_isolation`'s `flowers` case moved from
`TPHROURZ` to `TPHROURS` - the natural pool's cheapest for that word really did change, correctly,
not a broken assumption. README's score table moved again: 1-syllable Keys/Stroke (Lyk) `5.56 ->
5.55` - coincidentally the same number it was before the ergonomics-revision follow-up above moved
it to `5.56`, by an unrelated mechanism; not a revert of that change.

**Deliberately out of scope: the standalone continuation-stroke suffix (`rules/suffixes.toml`'s own
`+-S`/`+-Z`, a suffix struck as its own stroke rather than folded onto a word's last stroke) likely
has the same underlying gap in its own forward-generation direction, never offering both letters as
competing candidates.** Not investigated here - flagged as a possible separate follow-up, not
assumed to be a real issue until someone actually measures it.

**24 words checked by hand against an unattributed phrase-briefing cheat sheet; 22 pinned as
deliberately arbitrary briefs, 2 pinned with a frequency trade-off, 1 rejected outright.** The
source was never actually Magnum's own theory - it was an unattributed README the user happened to
like the look of, not something to treat as authoritative on its own. Every entry was checked
individually against lyk's own real, deployed outline and the real dictionary's own collisions
before being pinned (`cargo run -- lookup <word>`, `generate::index` for collision text) - nothing
was imported wholesale. This is not a new mechanism: these are plain `[word]` literal overrides,
the same ones `up`, `against`, `perhaps`, and the rest already use, and this project's own stated
position already permits a brief with zero phonetic connection to its word (see `docs/briefs.md`
and the README's own "Lyk beats Plover here" paragraph) - the only thing new here is sourcing a
batch of them from outside Plover's and Lapwing's own gold dictionaries.

22 pinned clean, no collision, each one a real, measured drop in keys for a word common enough
that it matters daily: `knew` (`TKPHAOU` 7 keys -> `-PZ` 2), `liked` (`HRAOEUBGD` 9 -> `-FLD` 3),
`found` (`TPOUPBD` 7 -> `-FBD` 3), `believed` (`PWHREFD` 7 -> `-BLD` 3), `believe` (`PHREF` 5 ->
`-BL` 2), `can't` (`KAPBTS` 6 -> `*BG` 3), `find` (`TPAOEUD` 7 -> `-FPBD` 4), `means` (`PHAOES` 6
-> `-PLS` 3), `bring` (`PWREU` 5 -> `PWR` 3), `their` (`THAER` 5 -> `-BLS` 3), `thing` (`THEUPG` 6
-> `-FRLG` 4), `thought` (`THAUT` 5 -> `-LGT` 3), `wasn't` (`WAEPT` 5 -> `-FSZ` 3), `weren't`
(`WR-PBT` 5 -> `*RP` 3), `wouldn't` (`WOPBT` 5 -> `*LD` 3), `got` (`TPWOT` 5 -> `-GTD` 3),
`couldn't` (`KUPBD` 5 -> `*BGD` 4), `think` (`THEU` 4 -> `-PBG` 3), `these` (`THEZ` 4 -> `-RPG`
3), `those` (`THOZ` 4 -> `-FBL` 3), `doesn't` (`TKUPBT` 6 -> `*RBGZ` 5).

2 pinned with a deliberate, checked trade: `keep` (`KAOEP` 5 keys -> `KP` 2) bumps `examine` off
`KP` - confirmed `examine` has other legal candidates and lands on `KP-PB` (4 keys), not
unresolved. `has` (`HAZ` 3 keys -> `HA` 2) bumps `ha` (the interjection) off `HA` - confirmed `ha`
lands on `HAE`, not unresolved. Both are the obviously-correct side of the trade: `keep` and `has`
are far more common than `examine` and the interjection `ha`.

1 rejected before it ever shipped: `like` -> `-FPL` would have collided with a *reserved* stroke,
not another word - `-FPL` is `rules/reserved/punctuation.json`'s own chord for `{.}`, the period.
`build` catches this today with a hard error ("wants the outline... which 'reserved (a punctuation
mark)' already has"), so it never reached the dictionary, but the diagnostic that first screened
all 24 candidates had only checked collisions against other *words* (`generate::index`), not
against the reserved-stroke set - a real gap in that check, not just bad luck. Anyone running a
similar word-vs-word diagnostic in the future should check `rules/reserved/*.json` too, not just
`generate::index`'s word collisions.

**Measured, not guessed.** Full test suite still 84/84, clippy warning count unchanged (115), no
new unresolved words (445, same as before this batch) and no new stranded words (0). README's own
aggregate numbers moved for real: overall Keys/Stroke (Lyk) `3.32 -> 3.29`, and the
frequency-weighted usage table's one- and two-syllable rows `2.95 -> 2.92` and `4.76 -> 4.74` -
this batch of 22 words is common enough to move the dictionary-wide average even though it's a
tiny fraction of the vocabulary by word count.

**The solver's "no match" escape is priced as fingerspelling, not 1,000x a word's worst
candidate - so a rare name can no longer outrank a common word.** Found by tracing why `early`
(said ~85,000 times, rank 694) had no one-stroke outline while `ERL` went to `errol` (975 times).
`early` had `ERL` in its own candidate pool at exactly `errol`'s cost, and the solver was finding
the true minimum - the objective was the problem. `ERL`'s cluster (`early`, `errol`, `earle`,
`earl`, ...) had more members than the four-rung star ladder has texts, so someone had to be left
unplaced, and leaving a word unplaced cost `1,000 x` its own worst edge: for `earle`, about
`1.1e12`, against `8.5e10` for `early` taking a whole extra stroke. Every rare name in a crowded
cluster was effectively a hard constraint. Now `no_match_cost` charges what being unplaced really
costs - one stroke per letter, the word fingerspelled - floored at one stroke worse than the
word's own worst real candidate, times the word's frequency weight like every other edge.

Measured against the build right before it: frequency-weighted strokes per word `-0.0005`, keys per
word `-0.0037`. Words whose best outline improved include `guys` (`TKPAOEUS` -> `AOEUS`), `early`
(`ER/+HREU` -> `ERL`), `exactly` (`SA*LGT` -> `ELG`), `mayor` (`PHAE/+-R` -> `PHAEUR`), `bath`
(`PWA*T/+*` -> `PWA*T`), `horror`, `lily`, `cabin`, `logic`, `carbon`. In the five Gutenberg texts,
tokens where lyk needs more strokes than Plover fell from 341 to 208. Words the rules could not
place rose from 445 to 490; the commonest of the 45 newly unplaced words is `lok` (rank 21,840) -
every one is a rare name or variant spelling. `ice` gave `AOEUS` to `guys` (442k vs 58k uses) and
moved to `AO*EUS`.

**Same commit: the solver stops each Dijkstra at the sink.** Potentials are capped at
`dist[sink]` for every node (the standard early-exit form of successive shortest paths), and each
edge stores its own reverse index instead of a `HashMap<(usize, usize), (usize, usize)>`. The
giant ~3,700-word component went from ~8.8 s to ~1.3 s; `build` from 19.5 s to ~13 s. The
objective value is identical; 26 words moved between exactly-tied options (the only common one is
`basically`, `PW*BLG` -> `PW-FBLG`, tied with `bicycle` to the cost unit). A new test,
`solve_contested_matches_brute_force_with_escapes_across_many_seeds`, checks 300 random
over-subscribed graphs (escapes included) against brute force.

**The bare letter "i" is no longer a dictionary word; "I" and its contractions are written
capitalized; `eye` and `oh` pinned to their plain strokes.** The frequency list spells the pronoun
lowercase, so the letter "i" inherited the pronoun's ~27M count and held `AOEU`, the stroke `eye`
wants - while every "i'm"/"i'd"/"i've"/"i'll" entry and the phrase "i think" were deployed with a
lowercase i. The live tape (`~/.local/state/keymux/steno-tape.txt`) shows `AOEU` struck for "eye"
and producing " i" instead. Now: `ranked_words` keeps only "a" among single letters; phrase
enumeration looks a bigram's "i" up as the "I" entry (`entry_word`); `write_json` capitalizes the
pronoun on the way out (`written`). With "i" gone, `aye` (30k uses) took `AOEU` from `eye` (82k)
anyway - one stroke for `aye` outweighs three keys for `eye` under the strokes-then-keys order -
so `eye = "AOEU"` is pinned in `rules/briefs.toml`. `oh` (2.3M uses, rank 56) sat on the 7-key
`O*ERBGS` for the same reason (`owe` held `OE`); the tape shows `oh` being typed letter by letter
rather than with that brief, and `OE` struck and producing "owe". Pinned `oh = "OE"`; `owe` moves
to `O*E`, `ohh` to `OE/+*`. Frequency-weighted keys per word `-0.017`, strokes per word `+0.00005`.
The "i think" phrase entry (`AOEUPBG`) is gone - it was the letter's stroke merged with "think";
`EU` | `-PBG` is `EUPBG`, the "ing" suffix's own word entry. One "I" phrase ships: "I would"
(`WOEU`).

**Bare contraction tails (`'s`, `'d`, `'ll`, `'re`, `'m`, `'ve`, `'t`, `'n`, `'a`) are no longer
dictionary words.** The frequency list's tokenizer splits "I've" into "i" + "'ve", so each tail
carries the whole contraction family's count (`'s` rank 6, `'re` 32, `'ll` 44, `'ve` 63) and was
claiming short strokes - `ES`, `TUR`, `UL`, `UPL`, `EUD`, `*U` - that it can never use: struck
alone it would type " 've", space included. Found when reserving `*U` for fingerspelling pushed
`'ve` onto `U` and `you` (rank 1) onto `KWRAOU`. `ranked_words` now skips
`generate::CONTRACTION_TAILS`; clipped colloquial words that are real words on their own
(`'cause`, `'bout`, `'em`, `'til`) stay. Freed strokes went to `um` (`*UPL` -> `UPL`), `guess`
(`TPWES` -> `ES`), `you'll` (`H*UL` -> `UL`), `tour` (`TAOUR` -> `TUR`), `id` (`*EUD` -> `EUD`).
Frequency-weighted keys per word `-0.0017`.

**Plover's glued fingerspelling alphabet ported into `rules/reserved/punctuation.json`: 26
lowercase (`A*`, `PW*`, ... `STKPW*`, writing `{>}{&a}`) and 26 capitals (`A*P`, ... writing
`{&A}`).** Until now there was no way to fingerspell in running text at all: spelling mode's `~`
has no physical key yet, and the Emily's `-LGTS` alphabet only sends modifier key presses. keymux
already parses both `{>}` and `{&...}` (`steno/meta.rs`), so this works with no keymux change. None
of the 52 strokes was already reserved. Cost, measured: frequency-weighted keys per word
`+0.0005`; the words that moved are `captain` (`K*P` -> `KAPT`), `eh` (`*E` -> `A*EU`), `ahh`
(`A*` -> `A/+*`), `uhh`, `zip` (`*EUP` -> `S*EUP`), and rarer ones. Number-bar, `-RBGS`,
trailing-hyphen and initial-with-period variants were left out - the number bar isn't in lyk's
stroke model, and the rest double the stroke count for little use. This is also what
`no_match_cost` prices an unplaced word as.

**A stroke now weighs 25 keys in `candidate_cost`, not 1,000.** Three fixes in a row (`you`/`'ve`,
`eye`/`aye`, `oh`/`owe`) had the same root: once the solver multiplies cost by frequency, a
1,000-key stroke let any rare word saving itself one stroke beat any number of extra keys on a far
commoner word. 25 is the smallest round number above the 24 keys one stroke can hold, so for any
single word fewer strokes still wins outright; only cross-word trades change. Measured
against the build before it, sweeping 5 / 10 / 20 / 25 keys per stroke: frequency-weighted keys per
word `-0.027 / -0.026 / -0.025 / -0.024`, strokes per word `+0.0004 / +0.0003 / +0.0002 /
+0.0002`, top-10k words gaining a stroke `- / 16 / 11 / 8` (commonest: `wagon`, rank 4,331,
`WA*PB` -> `WAG/+-PB`). Improvements include `like` (`HRAOEUB` -> `HRAOEU`), `hey` (`HAEU` ->
`HAE`), `day` (`TAEU` -> `AEU`), `better` (`PWOERT` -> `PWERT`), `wanna` (`WA*UPB` -> `WAPB`),
`young` (`KWHUPBG` -> `HUPBG`), `another`, `next`, `care`. `build`'s keys per word on the shared
vocabulary went `3.349 -> 3.303` at an unchanged `1.015` strokes. Unplaced words 489 -> 504, all
rare names. The `eye`/`oh` pins stay - the tape shows those are the strokes reached for.

**Build performance, no output change.** `build` 19.5 s -> ~8.6 s across this batch, with
`out/lyk.json` byte-identical before and after each of these two steps (sha256 checked): the bonus
`Origin::Short` pass reuses the candidates the pool already enumerated instead of re-running
`enumerate_candidates` for all ~65k words, and the pool's own enumeration runs across every core
(`enumerate_in_parallel` - the function is pure, so order and content are unchanged). `score
--check-readme` generated the whole dictionary once per README table (five times, ~28 s); it now
tallies once (~5 s), and `score --write-readme` rewrites stale tables in place between their own
markers. (The solver's own speedup is logged with the no-match change above.)

**`working` repinned to `WOG`; `cheapest()` ties settled by ergonomics, then the outline; three
new quality tests.** `working` (rank 377) was pinned to the two-stroke `WORBG/+-G` for family
consistency with `work`, on the old "no partial chords" objection - which the cost-only rule
retired. The live tape shows `WOG` struck for "working" eight times. `wog` moves to `WO*G`; the
`work` family's compounds follow (`hardworking` `HARD/+WOG`), and `WORBG/+-G` stays as a backup
entry. Weighted strokes per word `-0.0003`. Separately, `best_entry_per_word` (behind `cheapest`
and the backup pass's stem index) broke `(strokes, keys)` ties by whichever entry was pushed first,
and the backup pass pushes in `HashMap` order - 2,080 words could flip their reported cheapest
outline run to run. It now breaks ties on ergonomics, then on the outline itself; primaries are
unchanged, about 100 extra backup entries appear from the now-stable stem choice, and three builds
in a row hash identically. New tests: `no_two_raw_entries_share_an_outline_text` (`write_json`
keys by text and would silently drop a duplicate; the existing collision test only sees each
word's cheapest entry), `cheapest_does_not_depend_on_entry_order`, and
`the_commonest_words_have_one_stroke_and_no_ladder_marker` (top 1,000: no `/+*` marker outline,
and only `american`/`lt`, which have no one-stroke candidate at all, may be multi-stroke).

**26 Lapwing commands ported into `rules/reserved/commands.json`: Home/End/Page Up/Page Down on the
`STPH` movement family, Shift-select versions of every movement (`STPH*...`), and F1-F12.** The
handoff's Lapwing parity check found these as the real gaps (lyk had 100% of Plover's commands but
lacked 71 Lapwing outputs). Lapwing's `#` number-key variants, repeated-arrow chords, and
Plover-engine commands with no keymux equivalent were left out. Only `foi` (`TPWO` -> `TPWO*`) and
the phrase "if one" (`TPWUPB`) lost a stroke; no measurable cost.

**Word families: `src/family.rs` links a word to its stem by spelling, confirmed by sound, and the
backup pass gives every linked word its stem's own outline plus the ending's stroke.** Before this,
the only stem-plus-ending backups came from the sound-based direction (a), which needs the ending
to be a syllable of its own: in the top 10,000, 78% of "-ing" forms, 22% of "-ed" forms, and 7% of
"-s" forms had one, so `called` had no `KAUL/+-D` and `looks` no `HRAOBG/+-S`. A link needs the
stem's spelling (with e-drop, consonant undoubling, i-to-y, and "-es"/"-ies" handled), the exact
sounds that ending adds after some pronunciation of the stem, and a stem said at least 1/50th as
often as the word (`need` is not `ne` + "-ed": 1,040,131 uses against 4,128). Family backups skip
the fragment check: both halves are already real outlines, and the check was refusing honest ones
built on briefs (`fight` `TPAOEUT` + `+-G`). Result, top 10,000: 94-100% of every ending's members
reachable as stem plus ending (`-s` 1,370/1,372, `-ed` 644/648, `-ing` 601/606); backup entries
24,000 -> 38,600; no primary changed; frequency-weighted keys per word `-0.005` because some words'
cheapest path is now the family entry (`instructions` `STRUBGS/+-Z` instead of three strokes).
`gettis` lost a coincidental `ET/+-S` to `gets`. README syllable tables moved for 2+ syllables (3
syllables 5.25 -> 5.17 keys/stroke). New `cargo run -- family [word]` prints one family or the whole
dictionary's numbers, including how often a member's own one-stroke primary starts from its stem's
keys (`-s` 77%, `-ed` 66%, `-ing` 56%) - the primaries themselves are untouched by this change.

**Family-shaped one-stroke outlines (`Origin::Family`), with a two-key preference.** The family
backups made every member reachable as stem plus ending, but each member's fastest outline was
still chosen alone: *build* `PWHR`, *builds* `PWEULDZ`, *builders* `PWEURLDZ`. Settling now runs in
passes. After the first, each family member is offered its root's settled outline with every
ending's right-hand key added to the last stroke, and everything is settled again from the same
starting state until the offers stop changing (measured: 18,140 offers, then 239 changes, then
13). Measured with no preference, a 1-key, and a 2-key discount on those offers, against the
previous commit:

| Discount | Weighted keys/word | -ed / -s / -ing members starting from the stem | building |
|---|---|---|---|
| 0 | -0.026 | 74% / 81% / 63% | `PW-LG` |
| 1 key | -0.023 | 79% / 84% / - | `PW-LG` |
| **2 keys (chosen)** | **-0.018** | **83% / 88% / 71%** | **`PWHR-G`** |

Two keys is the smallest discount that makes the whole *build* family share `PWHR` (`PWHR`,
`PWHR-Z`, `PWHR-G`, `PWHR-GZ`, `PWHR-R`, `PWHR-RZ`), and it still nets fewer keys than before,
because most family shapes were cheaper anyway (*days* `AEUZ` instead of `TKAEUZ`). Words gaining a
stroke: one in the top 10,000 (`etc`, `ETS` -> `ET/+SERT`). Some members trade a key for
consistency on purpose (*talked* was `TOBGT`). The stranded-word guard skips family-shaped words,
which chose a pricier outline deliberately; no other word is stranded. Cost: `build` takes about
18 s instead of 8.6 s, since peeling and the solver run up to four times. Against the dictionary
deployed before this branch, the branch as a whole is now -0.072 weighted keys per word and -0.003
strokes per word. `liked` keeps its literal pin `-FLD`; "-ing" after a K sound (*talking*,
*looking*, *working*) has no key left to add and needs its own convention.

**False families removed: the most frequent valid stem wins, and `rules/families.toml` lists
coincidences.** Checking which outlines the family pass changed showed collateral was small (808
words outside any family moved, 46 of them in the top 10,000, net weighted cost zero) but some links
were wrong: *better* = *bet* + "-er", *moment* = *mo* + "-ment" (which cost *moment* a key), *feed*
= *fee* + "-d", *robber* = the name *robb* + "-er", *lived* = *liv* + "-d". Spelling plus sound can't
tell these apart, so: among stems that pass, the most frequent is chosen (fixing *robber*, *lived*,
*died*), and about 150 coincidences found by reading every derivational link in the top 15,000 and
every short-stem link are listed as `not_family`. Effect against the previous commit: weighted keys
per word `-0.0004`; *moment* back to `PHOELT`, *living* `HREUFG` and *lived* `HREUFD` now match *live*
`HREUF`, *died* `TKAOEUD` matches *die* `TKAOEU`. Words that lose a cheap but coincidental family
shape: *forest* (`-FRT`, "for" + "est") is now `TPO*RS`, *truly* `TRAOUL`, *upper* `AURP`.

**Family rules for an ending whose key the root already holds, and family roots locked after the
first pass.** Two more rules join "add the ending's key": if the root's last stroke already holds
it, add the star too (*needed* `TPHA*ED`, *thinking* `*PBG`); and "-ing" on a root ending in the K
chord `-BG` swaps it for bare `-G`, Plover's own convention (*talking* `TAUG`, *looking* `HRAOG`).
The star alone wasn't enough: *talking* `TA*UBG` is two keys over `TAUG`, and even a three-key
preference (measured: +0.006 weighted keys/word) left *looking*, *taking* unchanged. Separately,
roots drifted: in a later pass *come* gave `KUPL` to *cum* for the equally long `KOPL`, after
*coming*/*comes* had been offered `KUPLG`/`KUPLZ`. Every family root is now locked to its
first-pass outline (won on cost alone), which nothing else may take, moving only to a strictly
cheaper outline of its own - an early version without that escape stranded *russian* and *wince*,
and one without reserving the outline left *ed* with no outline at all. `cheapest` now applies the
same two-key family preference, so *talked* reports its family primary `TAUBGD` rather than a tied
bonus `TO*BGT`. Against the previous commit: weighted keys/word -0.0046, strokes/word -0.0014;
top-10k members following their family: -ed 85% -> 89%, -s 89% -> 92%, -ing 71% -> 83%, -er 86% ->
90%. `build` 18 s -> ~12 s (fewer passes needed). Four top-10k words gained a stroke (*relatively*,
*openly*, *releasing*, *argh*).

**Irregular past forms and plurals join their stem's family by rule.** `rules/families.toml` now has
`[past]` (about 150 verbs: past tense and participle to stem) and `[plural]` (men, women, children,
feet, teeth, mice, geese). They're linked as stem + "-ed" / stem + "-s" without the spelling or
sound check, so the family rules write a past tense as its stem plus `D` however it's spelled:
*built* `PWHR-D`, *said* `SED` -> `SAEUD`, *told* `TOLD` -> `TELD`, *made* `PHAED` -> `AEUBGD`,
*left* `HREFT` -> `HREFD`, *came* `KAEPL` -> `KUPLD`, *took* `TAOBG` -> `TAEBGD`, *given*
`TKPWEUF` -> `EUFD`, *did* `TK` -> `*D`, *been* `PW` -> `-BD`, *children* `KHEURPB` -> `AOEULDZ`.
Several of these are a key or two longer than the brief they replace; that's the trade - one rule
("past = stem + D") instead of a separate memorized brief per verb. Weighted keys per word +0.002,
strokes unchanged, no top-10k word gained a stroke. *wound* and *found* were left out: their other
senses (an injury; to establish) carry their own families (*wounded*, *founded*).

**Prefixed words follow their stem: `rebuild` `RE/+PWHR`.** `crate::family::prefix_links` ties a
word to `re-`/`pre-`/`un-`/`dis-`/`mis-`/`over-`/`under-` + another word when the spelling splits
that way, the word's pronunciation ends in the stem's, the stem has at least three letters, and the
stem is said at least 1/50th as often. Each is offered the prefix's stroke (`RE`/`PRE` fixed, the
others the prefix word's own outline) followed by the stem's settled outline, through the same
`Origin::Family` offer and two-key preference; a locked family root may move onto it because it is
cheaper after the preference. Before, `rebuild` was `RE/+PWEULD`, whose second stroke alone is
*billed*. Now *rebuild* `RE/+PWHR`, *rebuilt* `RE/+PWHR-D`, *rebuilding* `RE/+PWHR-G`, *remake*
`RE/+AEUBG`, *retreat* `RAE/+TRAET` -> `RE/+TRAET`. Weighted keys per word -0.0002, no top-10k word
gained a stroke. Spelling coincidences (*remorse*, *research*, *present*, *uncle*, ...) are in
`not_family`.

**Tried and dropped: blending the keymux tape into word frequencies.** A `personal` command counted
every word in `~/.local/state/keymux/steno-tape.txt` (61,537 words, 7,090 distinct, words typed at
least twice) and blended them in at a 10% share of the total weight. Measured against the same
build without it, it moved 615 words' outlines, and the losses were the wrong kind: *day* lost
`AEU` to *ay* (15 tape uses, boosted about fourfold), breaking the *day*/*days*/*daily* family;
*image* lost `EUPL` to *im*, a casual qwerty spelling of "I'm"; *love* gave `OF` to *off*. The tape
is too small and too noisy (casual spellings, misstroke outputs) to reweight a 100,000-word
dictionary. It stays what it has been good for: targeted evidence for a specific word (`eye`,
`oh`, `working`). No code shipped.

**Possessives and "'s" contractions get one stroke: `+-PBTS`.** `temptation's` could only be typed
by hand (word, the `-PBT` apostrophe stroke, then `+-S`), and a live attempt showed how easily that
misfires: without the join key held, the plain `S`/`-S`/`-Z` that follows `-PBT` is not a
continuation, the engine finds no entry for the pair, and its last-resort reading turned the
apostrophe into "nts". Now `-PBT` plus the `S` key, joined, is a standalone suffix (`"'s"` in
`rules/suffixes.toml`): `TPH*GS/+-PBTS` types `temptation's`, and the same stroke covers "John's",
"it's". A plural possessive is the plural plus `-PBT` alone (`dogs'`). The only dictionary change is
the new suffix entry.

**Extra one-stroke entries fill the gaps (`Origin::Extra`), and the "exactly one single-stroke
outline" rule is now "exactly one *primary*".** The old rule was already untrue (about 13,000 bonus
short forms, alternates, and star variants existed) and the user's call is that a word having
several one-stroke ways in is fine as long as none of them costs another word anything. After
primaries, bonus short forms, alternate pronunciations, backups, and phrases are all placed, each
word's remaining one-stroke candidates (gold briefs from Plover and Lapwing, the plain rules reading,
a spelling variant, an `-S` respelling, a family shape) take whatever strokes are still unclaimed:
at most 3 per word, cheapest first, each within 3 keys of the word's own outline (an unbounded
version added Plover's long oddities, seven of them for *your* and *gonna*), never a star or
`/+*` ladder marker. `best_entry_per_word` ranks `Origin::Extra` below every other entry (as it
does `Alternate`), so `cheapest`, `lookup`, `explain`, `quote`, the family report, and phrases keep
using the primary. Measured: 12,263 extras added (2,746 words in the top 10,000, 356 in the top
1,000: *like* `PHRAOEUBG`, *people* `PAOEPL`, *make* `PHAEBG`, *to* `TPO`); 0 existing entries
removed or changed. Test: `extra_entries_fill_gaps_and_never_become_a_words_reported_outline`.
Rewrote the rule in `docs/README.md`, `README.md`, `docs/collisions.md`, and `docs/briefs.md`.

**The dictionary is written as seven files, and keymux reloads per file (`src/output.rs`).** One
4 MB `02-lyk-words.json` meant two things: a reader could not tell a primary from a `+` backup
without a tool, and keymux, which rebuilt its whole dictionary whenever any file changed, reparsed
all of it for every edit. `build` now writes one file per `Role` (words, short, backups, extras,
alternates, phrases, suffixes, chosen from each entry's `Origin`), sorted so the bytes are stable,
and skips rewriting a file whose bytes already match, so keymux sees an unchanged file as
unchanged. `deploy` overwrites every file (simple on purpose) and removes `02-lyk-*.json` files this layout no
longer writes. Checked: the union of the seven files equals the previous single file's 151,444
entries exactly, no outline in two files, a second build leaves every file untouched. keymux side
(branch `steno-per-file-cache`): each file is parsed on its own and kept; `stat` says what changed,
the dictionary is the per-file tables layered (no merge copy), each file has its own on-disk cache.
Measured on this dictionary: whole-theory cold parse ~110 ms, restart from per-file caches ~12 ms, a
reload after one small file changed ~19 ms with ~0 ms merge (the old path hashed all 7+ files and
reparsed everything: roughly 100+ ms plus an 80 ms clone-merge). Docs: new `docs/files.md`.

**Phrases compete for strokes (`src/phrases.rs`).** A phrase used to be committed only into a stroke
nobody held, so the commonest pairs lost to the rarest words (`it is` to `sit`'s backup, `in the` to
`antonio`). A phrase now takes a held stroke when the pair's frequency times one stroke beats the
word's frequency times what it loses by moving; the 1,500 commonest words keep their primary, stems
keep theirs, hand-written `[word]` outlines and suffixes are never taken, and a word that loses a
stroke is given its best free candidate (or its plain-rules reading) so it never ends with nothing.
`PHRASE_TOP_N` 10,000 -> 20,000. Sized first with `tools/phrase_sim.py` on two corpora (+8% of word
pairs), then measured with the quote benchmark against the same code with displacement off: 1,133 ->
1,070 strokes (103 passages), 5,866 -> 5,673 (416 passages); phrases 3,308 -> 7,292, 854 of them
displacing a rarer word. The stranded-word guard stays at 0. A larger list (40,000) saves another
1.6% but makes 13,500 phrases; not taken. Docs: `docs/phrases.md`.

**The `th` family is pinned to `TH-` (`rules/briefs.toml`).** `their` `-BLS`, `those` `-FBL`, `these`
`-RPG` (each 3 keys, chosen for key count alone) are replaced by `THAER`, `THOZ`, `THEZ`, with
`theirs` `THAERS`; `they` `THE` and `they're` `THER` were already there. Reason: the family should be
readable from the first key, and the bare right-hand chords are awkward to hit. Cost: one or two
keys on three very common words. Open: `find` `-FPBD`, `thing` `-FRLG`, `think` `-PBG` and about
forty other vowelless right-hand chords are chosen by key count, and the ergonomics term (under one
key's weight) is too small to stop an awkward one winning.

**Only strokes a hand can press (`Stroke::typable`, `docs/typable.md`).** The right pinky's `-T -D /
-S -Z` block cannot take a diagonal pair or exactly three keys; `cadence` came out as `KAEUPBSD`,
which cannot be played (found by typing it). 4,760 outlines broke the rule. It is a hard filter at
every point a stroke is produced (candidates, backups, family shapes, phrase merges, alternates),
and a candidate that needs it is split instead of dropped: `-SD` -> `-S` + `+-D`, so `cadence` is
`KAEUPBS/+-D`, but only when no one-stroke repair is free: a candidate with a pinky key swapped for its voiced or unvoiced partner (`-TZ` -> `-TS`, `-SD` -> `-ZD`) is offered first and wins on cost, so `cadence` is `KAEUPBTS`. Of ~1,090 untypable primaries, 653 stay one stroke, 245 became two. A hand-written outline that breaks it stops the build. After: 0 untypable outlines,
stranded 0, 106 tests; four rare words lost their outline (`cleansed`, `pulsed`, `blitzed`,
`repulsed`: the repair fails the voiced-`-D` consonant check). Left-hand and other fingers were not
limited: only this pinky block was reported. A per-person hand profile for softer limits was
proposed and not built.



**(Removed since: see the last entry.) The deployed fallback plugin is 8x smaller (`05-lyk-orthographic-fallback.rs`).** 1.45 MB of its
1.45 MB was the stem table: every one-stroke entry in the dictionary (56,000 rows, the same word
under its primary, short form, backup and extras), found by a linear scan on every miss. It now holds
only primaries, only the 10,000 commonest words, searched by binary search: 10,000 rows, 181 KB. The
rest of the file is the rules tables, a few KB. Nothing a user can see changes except that a run
starting with a rare one-stroke word reads from its sounds. Still to regenerate with `deploy`.

**A reduced "-er" keeps its `R` when its onset goes on the left (`Rules::continuation`,
`src/rules.rs`).** When a reduced syllable's onset would not fit on the stroke before it and its
consonants did not fit on the right hand of a continuation stroke in order, the onset went on the
left and the rest was rebuilt from the syllable's *coda* alone, which for "-er" is empty: *amber*
was `APL/+PW` ("amb"), *gardner* `TKPWARD/+TPH`, *catheter* `KA*T/+T`. 88 primaries read a
consonant short. Now `APL/+PW-R`, `TKPWARD/+TPH-R`. Docs: `docs/syllables.md`.

**A sound can only explain a key on a stroke it can be on (`Rules::stroke_windows`,
`src/rules.rs`).** The fragment check let any syllable's sound explain any key of the first or last
stroke, right for a one-stroke brief (every syllable is on it) and wrong for a multi-stroke one:
*dictate*'s second stroke's "t" explained the `T` of the first stroke's `TK`, so the `K` was a
"fragment" and the repair `TEUBG/+TAEUT` (tick-tate), one key cheaper, won the word and its whole
family; *seldom*'s first-stroke "l" did the same to `-PL`, giving `S-L/+TKOL`. The window is now
`syllables − strokes + 1` syllables from each end. Docs: `docs/briefs.md`.

**Tried and not taken: charging a brief, family shape or short form for taking a word's own plain
reading.** A common word's non-phonetic candidate (Plover's misstroke `TARBG` for *dark*, repaired
to `ARBG`; *like* `HRAOEU` plus S for *likes*) takes a rarer word's one derivable stroke whenever
its count times a key outweighs the rare word's count times a star (*arc* `AR/+KR`, *hunk*
`HUPB/+-BG`, *lice* `HRAOEUS/+*`; 1,337 primaries sit on a stroke Plover and Lapwing both give
to a different word). A surcharge of one stroke's weight times the owner's count on such an edge
in the solver fixed *arc* (`ARBG`, *dark* to `TARBG`) but not *hunk* or *lice* (a family shape's
discount still wins), and cost 0.02 keys per word on words ranked 100 to 5,000, which are the ones
that are right today. Not kept. The displaced word's way in is the star ladder, then the
stem-plus-suffix reading (next entry), then `/+*`.

**The stem-plus-suffix reading is in the primary pool (`enumerate_candidates`, step 2b).** A word
whose one-stroke fold was taken had no rules-derived two-stroke form to fall to: the pool held the
fold, its star rungs, whatever Plover and Lapwing list, and the `+*` marker rungs. *pearly* was
Plover's `PER/+HREU` with the learnable `PERL/+EU` only a backup; *lice*, *mart*, *dock*, *sock*
and 1,680 other primaries ended in a bare `/+*`. Now the trailing reduced syllable's own
continuation stroke after the reading of the rest (`Rules::suffix_split`, up to two syllables
peeled) is a candidate too, at its honest cost, so it sits above `/+*` and a two-stroke gold brief.
After: 1,415 primaries end in `/+*` (one-syllable words have no suffix to unfold), 437 words
unplaced (was 483), *pearly* `PERL/+EU`, *rabble* `RAB/+-L`, *thermal* `THERPL/+-L`; the top 1,000
and 100-1,000 bands are byte-identical. Docs: `docs/syllables.md`, `docs/collisions.md`.

**Bonus short forms are placed after backups and alternates, not before (`generate`).** The bonus
pass (every `Origin::Short` form still free) ran right after primaries, so a one-off short form
could hold the text a stem-plus-ending backup or another pronunciation's reading wanted. A backup
is two things a learner already knows; a bonus short form is a memorised extra. Reordered:
primaries, alternates, backups, then short forms, then phrases and extras. 801 more backup entries
(39,491 to 40,292), 210 more alternates, keys per word unchanged in every band. Docs:
`docs/brevity.md`.

**Phrases take a stroke only from words past rank 5,000, only for the 1,000 commonest pairs, and
never a backup (`src/phrases.rs`).** The takeover rule priced a pair's saved stroke against the
word's loss in keys, so a pair nobody will learn ("vicinity of", "with text", "blend of") took a
real word's plain stroke for the price of one star: 373 starred primaries had a phrase on their
plain stroke, 50 of them in the top 5,000 (*twenty* `TW*ET`, *vincent* `SR*EUFPBT`). A backup
could be taken for nothing at all, since the word's primary is cheaper than it. Now
`PROTECTED_WORDS` is 5,000, `TAKEOVER_TOP_N` limits takeovers to the 1,000 most frequent
eligible pairs, and `Origin::Backup` is not takeable. Phrases 6,936 to 6,148, of which 127 (was
930) took a word's stroke; starred-by-a-phrase 134 (15 in the top 5,000); keys per word down in
every band (100-1,000: 4.394 to 4.380; 1,000-5,000: 5.495 to 5.466). Docs: `docs/phrases.md`.

**Every word gets its one-stroke skeleton; the 5,000 commonest words are locked first
(`rules/plover.toml`, `generate`'s `LOCK_TOP`/`SKELETON_LATE_RANK`).** The one-stroke brevity
steps stopped at rank 8,000, a cliff nobody could see: 81% of words ranked 5,000–10,000 were one
stroke, 58% at 10,000–20,000, 41% at 20,000–50,000. Lifting every step for every word (measured
first with `--rules`) cut keys per word past 20,000 from 8.5 to 7.1 but made 197 top-5,000 words
worse, put arbitrary vowel-less skeletons on rare words, and took the build from 13 s to over ten
minutes (36,000 contested words). What landed: only the vowel-keeping `skeleton` (the derivable
one) at every rank; `shell`, `ends` and the vowel-less forms still stop at 8,000. A word past
8,000 holds its skeleton out of the family passes; then the 5,000 commonest words are locked
exactly (nobody takes theirs, they take nobody's) and one final pass settles everything with the
skeletons in. Build 14 s, 17,000 contested. Top 1,000 unchanged; 1,000–5,000: 8 worse, 55
better; 10,000–20,000 one stroke 58% to 73%; 20,000–50,000 41% to 58%; keys per word 5k–20k
6.76 to 6.55, 20k+ 8.52 to 8.04. Ergonomic average past 10,000 rose 269 to 301, ceiling moved to
320. Three holes found and closed on the way: a pinned word could take another pinned word's
text (*ended* took *ed*'s `*ED`, leaving *ed* unplaced); a root that moved left its reserved old
text unreachable (19 stranded words, fixed by an unstranding step that moves a word to an
unclaimed cheaper candidate of its own); and the phrase pass did not count a short-form primary
as a primary, so protection never applied to it, and rehomed a word only to a brief or reading
rather than its next short form. Docs: `docs/brevity.md`.

**Every multi-syllable word gets joined ways in: its syllables, its prefix, its suffix
(`Rules::syllable_paths`, `BACKUP_ENDINGS`, `BACKUP_PREFIXES`, two new suffix strokes).** The
one-stroke work above made rare words terse but not learnable: 17–37% of the words of two
syllables or more had no `+` way in at all (*machete* had only `PHEFPT`; *socrates* only short
forms), because a word's plain syllable reading was never added once a short form won its primary,
and a stem-plus-ending join existed only for thirteen endings and for prefixes that fold. Three
additions to the backup pass, none of which can change a primary:
(e) every word one syllable per stroke, joined — its folded outline, a reduced last syllable as a
suffix continuation, every vowel written, both syllable splits, the fixed prefix folded or struck
alone; an unstressed schwa that keeps its vowel is `U`, a short i `EU`, whatever letter spells it,
and a middle reduced syllable keeps its vowel (`PRA/+-F/+-T/+-BL` was the first attempt, and reads
as nothing); (f) a prefix struck as its own stroke before the stem's whole outline, for eighteen
prefixes (*unclear* `UPB/+KHRAOER` — a word the docs called structurally unreachable); and the
family links over a longer ending list that adds `-ation`, `-ist`, `-ish`, `-ism`, `-ize`, `-ous`,
`-ive`, `-ic`, `-al`, `-age`, `-ity`, `-ward`, `-en`, `-y`, `-or`, `-ible`. New suffix strokes:
`+-RB` -ish and `+AEUGS` -ation. Words of two syllables or more with a joined way in: top 1,000
63% to 99%, 5k–10k 72% to 98%, 20k–50k 82% to 99%; with two or more 22–37% to 83–93%; joined ways
in per word 1.0–1.5 to 3.8–4.2. One-stroke share in every band unchanged, top 5,000 primaries
unchanged; backups 40,856 to 176,611. A word whose primary a phrase took and whose plain reading
is now one of its own syllable paths gets that path as its primary instead of a bare backup.
Docs: `docs/syllables.md`, `docs/prefixes.md`, `docs/suffixes.md`, `docs/brevity.md`.

**Joins build on every link and on a stem's long form, without ladder markers, and fold when
they fit (`src/generate/backup.rs`).** The backup pass moved out of `generate` into its own module and
changed in four ways: a word gets a join for every ending it matches (`family::all_links`), not
just the first; a stem joins through its fastest outline and its plain rules reading when that is
a longer form; a stem's star-ladder marker stroke is dropped (1,927 joins carried a mid-word `+*`,
*sorting* `SOR/+*/+TEUPBG`); and a join of three strokes or more whose last stroke fits on the one
before is also offered folded (*sensible* `SEPB/+SUBL`). A stem's plain reading is only used when it
is two strokes or more: as a one-stroke stem it produced 600 more one-stroke backups that took
strokes the extras and short forms had. Backups 176,611 to 205,390; joined ways in per word 3.8–4.2
to 4.1–4.7; keys per word unchanged (3.278 to 3.277). Composition now runs on every core.

**The plugin reads two-stroke suffixes, and is tested against the rules end to end
(`src/rules/plugin.rs`).** The keymux plugin read a continuation one stroke at a time, so a
two-stroke suffix like `-ism` (`+EUZ/+-PL`) came back as raw sounds unless the dictionary had the
exact word. `Rules::resolve` and the plugin now both read a piece at a time (`piece_at`): a joined
pair that is a two-stroke suffix reads as the suffix. The plugin's source moved out of a
`format!` string inside `rules.rs` into `src/rules/plugin_template.rs.in` with `__NAME__`
placeholders, and a test now compiles the generated plugin with `rustc` and checks it reads a set
of outlines exactly as `Rules::resolve` does: before, nothing checked that the two agreed.

**The generator is split into modules, settles with interned ids, and builds in 8 s instead of 21
s (`src/generate/`, `src/rules/`).** No word's outline changed: every output file is byte-identical
before and after. `src/generate.rs` (3,500 lines, one 630-line function) became `src/generate/`
(`candidates`, `settle`, `solver`, `backup`, `fill`, `report`, and a short `generate()` that runs
the passes in order over a `Book` of entries and taken texts); `src/rules.rs` became `src/rules/`
(`brevity`, `fragments`, `resolve`, `plugin`). Where the time went, and what changed:
settling re-rendered every candidate's outline to a string on every peeling round (7.8 s); texts
are now rendered once, interned to dense ids per pass, and peeling is one worklist over how many
words hold each text, which reaches the same fixed point because peeling never takes a text
another unsettled word holds (3.3 s, components then solved on every core). The phrase pass
scanned all 400,000 entries for every takeover (2.7 s, now an index: 0.24 s). The backup pass
rebuilt its stem index every round (2.9 s, now built once and updated: 1.3 s). `cargo clippy
--all-targets` is clean under pedantic and nursery, which `Cargo.toml` now sets.

**Joins through the new endings build on the stem's plain reading (`src/generate/backup.rs`,
`src/family.rs`).** An audit of the 3,215 words linked through the sixteen endings added past the
family set found most were coincidences of spelling and sound (*final* = *fine* + `-al`, *mayor* =
*may* + `-or`, *really* = *real* + `-y`). A coincidence is harmless when the join still types the
word's own sounds, and harmful when the stem's outline is a brief: *andy* was `SKP/+AOE`, *and*'s
brief plus `-y`. So a join through one of those endings uses the stem's plain rules reading and
passes the fragment check, the stem is at least three letters, a word in "-ly" never links through
`-y`, and `not_family` now blocks the sound-based and two-word directions too (*wither* `W/+-R`).
Backups 205,390 to 204,551; joined ways in per word unchanged to two decimals.

**A name's count is cut to a tenth (`src/frequency.rs`, `Gold::is_name`).** The frequency list is
film subtitles, and dialogue says names constantly: 435 of the 5,000 commonest subtitle words are
names, and *matt* (said 7.6 times as often as *mat*) held `PHAT` while *mat* was `PHAT/+*`. lyk
types a name as its sound-alike outline after `KPA`, so the word should hold the stroke. A name is
a word Plover and Lapwing write only capitalized. A quarter was tried first and left *matt* ahead;
a tenth puts *mat* on `PHAT`. Seven of the 1,000 commonest words changed outline, by the solver
re-pricing around the names that moved: *plan* `PHR-PB` to `PHRAPB`, *class* `KHAS` to `KAS`,
*lovely* `HRUFL` to `HROFL`, *death* `TKEG` to `T*ET` (*degree* now has `TKEG`), *bar* `PWAR` to
`PWA*R` (*garbage*'s skeleton), and the names *york* and *mary*. 257 of the top 5,000 changed.
Keys per word 3.277 to 3.274. The commonest-100,000 window now holds 2,091 fewer rare names
(*agamemnon*, *aeschylus*) and 805 more ordinary words (*allegories*, *ameliorate*), so there
are 2,700 fewer backups; a name past the window still reads back from its sounds.

Blending in written English was measured first and rejected. The geometric mean of the subtitle
share and each word's share of the Google web bigrams (`bigrams_en.txt`, summed over both halves
of every pair) moved 36 of the commonest 1,000 words' outlines, almost all photo-finishes between
two words common in both (*thank* `THA` to `THABG` and *than* to `THA`, *love* `OF` to `HR-F`
with *off* taking `OF`), and it demoted the conversational words people do type: *okay* is said
225 times as often as it is written on the web, *honey* 62, *nah* 116. What it was meant to fix
was narrower: names (fixed above), subtitle sound captions (*sobbing* holding `SOBG` ahead of
*sock*), and foreign words in subtitled films (*tak* holding `TABG` ahead of *tack*). The last two
are homophone-marker cases and are handled with the ladder marker's replacement, not frequency.

**A short form pays half a stroke to take a one-syllable word's star (`STAR_SURCHARGE`,
`RulesTexts` in `src/generate/candidates.rs`).** 266 words had a bare `+*` marker because a longer
word's short form held their starred stroke (*donkey* `TKO*BG`, so *dock* was `TKOBG/+*`; *sonic*
`SO*BG` and *sock*). A star on a one-syllable stroke now means its sound-alike first. A hard ban
was tried and measured: keys per word 3.274 to 3.279, and *alone*, *alive*, *attack*, *hurry*
and *buddy* lost their one-stroke forms. Reserving the star only where two words share the plain
stroke still cost *alone* and *attack* theirs. The surcharge (12,500, half of `STROKE_WEIGHT`)
lets a short form keep the star only when it would otherwise cost a whole stroke and is much
commoner: keys per word 3.277, strokes unchanged, starred sound-alikes 2,056 to 2,186, bare
markers 1,325 to 1,234, and ten of the commonest 1,000 words moved (*care* `KAER` to `KAEUR`,
*treat* `TRAET` to `TRAOET`, *single* `S*EULG` to `SEUPBLG`, *window* `W*EUD` to `WOEUPBD`).
Replacing the `+*` marker itself was weighed and left alone: the 1,234 words still on it are
almost all names and interjections, with 129 real words, one of them in the commonest 5,000
(*suite*). The `simple` set the brevity gate also checked was a subset of `wanted` and is gone.

**Joins have every break and either vowel (`Rules::syllable_paths`).** Typing *compromise*, the
tape showed `KOPL`, `PRO`, `PHAOEUZ` struck plain: "column", "prah", "meyez". The natural way to
spell it syllable by syllable, but the dictionary had only the `+` forms, with the unstressed
vowel written `U` or dropped (`PR`). Two changes. (1) An unstressed vowel is also written with the
letter the spelling gives it, beside `U`/`EU`. (2) Syllable paths try every break of the
consonants between two vowels, one boundary at a time (`boundary_breaks`), instead of two:
*compromise* has `PRO`, `PR` and `PROPL` breaks, *lemon* five joins. Every one keeps the join key
on each stroke after the first: a joinless twin of every join (a file of the same strokes without
the `+`, so `KOPL/PRO/PHAOEUZ` would also have typed it) was built and removed the same day,
because the join key is what makes a continuation a continuation and not a word of its own.
Measured with the twin in: backups 201,931 to 368,491, joined ways in per word 4.1–4.7 to
6.0–8.0, 91–97% of words with two or more, one primary changed (*parfitt*, rank 65,894), keys per
word (each word's fastest outline only) 3.277 to 3.276. A backup with a bare `+` stroke in it
(13, *authorization*) predates this.

**Joins come from a lattice over the word's sounds (`src/rules/lattice.rs`, `lyk paths`).** The
syllable paths covered a handful of splits and could not write a cluster whose sounds share a key:
*co-mpro-mise* `KO/+PHRO/+PHAOEUZ` needs *m-p-r* as `PHR`, and the strict builder (keys in steno
order, none twice) refused it. A new builder lets a sound share keys already down and fall out of
steno order, up to two sounds a stroke, priced instead of refused. On it, a best-first search over
positions in the sounds lists the cheapest paths of two strokes or more, from syllable strokes down
to one sound per stroke, priced by where they cut and how they write each stroke. Each stroke count is its
own best-first search (an exact lower bound per count), with a quota per count: 24 paths of two
strokes, 24 of three, 12 of four, 6 of five, 3 of six, per pronunciation, joining the backups
beside the older directions. *complete* has 687 lattice paths and 56 in the dictionary (11 of two
strokes, 24 of three, 12 of four, 6 of five, 3 of six); none of the 56 lost its text to another
word. A flat cap of the cheapest N was tried first and rejected: at 12 it filled with two-stroke
paths and kept one three-stroke path. Sizes of the backups file, with the keys per word (each word's
fastest outline only) at 3.275 to 3.276 throughout: flat 6 is 19 MB, 12 is 30 MB, 20 is 45 MB, 40
is 83 MB; the quotas above are 76 MB (2.2 million entries, 21 s build, against 13 MB before); the
same quotas only for words with no one-stroke outline, and fewer for the rest, was 45 MB and was
rejected too, since *complete* has a one-stroke outline and is the word that was asked for.
keymux's load times are not given here: the figures first measured with `keymux steno lookup` were
wrong, because that command reads with the plain Plover layout and skipped every joined entry (see
the keymux entry below for the real ones). 41 words' primary entries changed, none in the top 5,000:
rare words that now have a backup can give their stroke to a phrase (*wa* `WA` to "with a", *sa* to
"is a"), and several multi-stroke primaries moved to a cheaper join (*lt* `EL/+TAOE` to `E/+-LT`).

## Long vowels written with their plain letter (2026-11-04)

*control* had `KOPB/+TROEL` but not `KOPB/+TROL`, the way Plover writes it, because the lattice only
offered a vowel as heard (`OW` is `OE`) or as one of the few spelled labels. A `[[plain_spelled]]`
rule now offers `OW` written with a plain *o* as `O`, for the joined strokes only: a primary is never
built from it. It does not fire for *oa*, *ow*, *oe*, *ou*, *oo*, *oi*, *ough*. *control* has 774
lattice paths (was 687) and its `TROL` forms are in the dictionary. Four primaries moved, all rare
(*ro* `RO` to `-R/+O`, *rolf*): the plain-spelled `-R/+O` gives *ro* a second outline, so the phrase
pass can let "are to" take `RO`. Clippy is clean and the tests pass; the backups file goes from 77 MB
to 76 MB, since the quota is spent on the new forms. Speed numbers are unchanged because they use each
word's fastest outline.

## keymux at millions of entries (2026-11-04, branch `perf-million-entries` in keymux)

Measured with the theory's real layout (`+` as an extra key) on the 400,000-word window, 3.6 million
entries: the old table (a hash map of heap-allocated outlines and a second one for reverse lookup)
took 9.1 s to parse a changed file, 0.94 s to restore from its cache, 830 MB, and 66 to 300 ms per key
press for the nearby-outlines view; typing into a lookup froze until the search finished. Now the file
is packed sorted arrays grouped by stroke count with each translation stored once, the cache holds
them as they are in memory and is mapped (0.6 ms to start, 76 MB), the first parse streams the JSON
(2.3 s), nearby outlines compare one contiguous run (about 1 ms), and a lookup runs on its own thread so
each key press cancels the search before it. JSON stays the file lyk writes; keymux bakes the packed
cache once per change. Open: lyk writing the packed file itself would remove the 2.3 s.

## Every word gets joins; a sound-alike takes the star (2026-11-04)

Counting the joined outlines per word found 929 words of two syllables or more with none (*hour*, *ok*,
*principle*, *dessert*, *honour*, *development*) and a fifth of the one-syllable words. Two causes.
(1) The syllable and lattice paths were only composed for words that already had an entry when the
backups ran, and a word whose plain reading was taken only got its short forms later (*development*);
they need only its sounds, so every ranked word with a pronunciation now gets them. (2) A word that
sounds like a commoner one (*hour*/*our*, *ok*/*okay*, *principle*/*principal*, *dessert*/*desert*,
*honour*/*honor*) lost every path to the commoner word, as it should. Its cheapest three two-stroke
and three three-stroke paths are now offered with the star marker stroke after them (`MARKED_QUOTAS`),
contested by the same commoner-word-first rule, and only for a word that has no join of its own. Result,
over words with a pronunciation: two syllables or more 98.3% to 99.9% (929 words with none to 56),
one syllable 80.0% to 98.0%, counting a marked join as a way in (the speed and coverage tables elsewhere
still do not). The phrase pass ignores a marked join when it asks whether a word keeps another
outline, otherwise *ar* `AR` and *hannah* `HAPB` went to "for a" and "has an". Primaries that moved:
*ro* and *rolf* (the plain-letter vowel above), and the short forms of *closet*, *condense*
and *strength*. 56 words are still without one, mostly where the fragment check refuses a glide
(*curious*, *curiosity*, *culinary*: `K Y UH`) or an unusual spelling (*apologise*, *realisation*).
Backups file 76 MB to 78 MB.

## Lapwing's spacing, dash and case strokes (2026-11-04)

Asked how to type `test - test` and how to undo a stray `KPA`, the reserved set had no answer: no hyphen
with spaces, no lowercase-next, no retroactive space. Lapwing's chapter 20 has all of them, so they are
added with its strokes and values (not Plover's variants): `H*PB` a hyphen with a space on each side,
`TPH-RB`/`TPH*RB` an en dash attached/spaced, `PH-RB` an em dash attached, `S-PD` retroactive space
(`{*?}`), `SP-S` suppress the next space (`{^^}`), `HRO*ER` the next word lowercase and `HRO*ERD` the word
just written lowercase. Two doc errors found on the way: `TK-LS` is `{^^}`, which types nothing, not a
dash; and `SP-LS` is `{*!}`, remove the last space, not a "literal stroke". The new strokes were held by
rare words (*harmony*, *machinery*, *suspicious*, *subpoenaed*, *lore*, *loder*), which settled elsewhere.
keymux already reads `lower_first_char` and `retro_case`. Not added: Lapwing has no caps lock or
uppercase-next either, so `KPA*L` stays the way to write a word in capitals.

## Vowels struck as the letter the word spells them with (2026-11-04)

*contemplation* was typed `KOPB/TEPL/PHRAGS` and missed three ways: no join key, `A` for the `AEU` of
*-ation*, and no `KOPB` because the `AA.a` spelled rule reads the *o* of *con* as an "ah" whenever the
word has an *a* anywhere. Each earlier hole (*control*) had been patched with one more `plain_spelled`
rule; that does not end. The general rule instead: line the word's vowel letters up with its vowel
sounds in order, and when the counts agree (a silent final *e* is not counted), any sound that meets one
letter may be struck as that letter (`[letter_vowel]`: a `A`, e `E`, i `EU`, o `O`, u `U`, for every vowel
sound). It is offered beside the heard and `[[spelled]]` vowels in both the lattice and the syllable paths,
priced as a spelled vowel, and a second version keeps the long vowels heard so `PHRAEUGS` and `PHRAGS`
both exist. Primaries are untouched except two rare words (*faz*, *nighttime*); about 18,000 words gain
backups, 3,800 lose some to the per-length quotas (the lost ones were mostly implausible vowel splits),
and the backups file grows 82.5 → 86.6 MB. Not covered: a vowel written with two letters (*ea*, *io*) or a
word whose letter groups and sounds disagree, which keep only the heard and `[[spelled]]` vowels.

## The word's spelling gets a lattice too (2026-11-04)

Letter-aligned vowels fixed one class of hole, but "spell it out the way it looks" still failed on
most words: a typist reading *evidence*, *zipped* or *hour* syllable by syllable says letters, and
the lattice only knew sounds. A crude oracle (split the letters at every syllable boundary, strike
each chunk letter by letter, ask whether that joined outline is held, for single-letter-vowel words
of the 3,000 most common) was met by 41% of words before and 73% after. The fix is not more rules:
the word's letters are read as a pseudo-pronunciation (`orthography.rs`) and the same lattice, with
its stroke building, pricing and quotas, runs over it, 6 / 6 / 4 / 2 / 1 paths per stroke count. Cost: the
backups file 86.6 → 109.6 MB (12/12/8/4/2 reached 78% at 134 MB, not worth it). Side effects, both
accepted: `hour` no longer needs its marked `OU/+-R/+*` (it spells itself), and about 30 rare words
(*hannah*, *mei*, *chai*, *wool*) moved from a one-stroke primary to a joined one, because they now
have spare outlines and the phrase pass may take their stroke (*hannah*'s `HAPB` is now *has an*).

## Reading the tape for big-word mistakes (2026-11-05)

Two hours of the tape: most of it single-word groping, but the multi-stroke misses were all one shape.
`PHOF` then `PHEPBT` for *movement* twelve times, `PART` `EUBG` `KUL` `AR` for *particular*, `KOPL`
`PHRAOET` for *complete* (that one was an older deploy). In each, the typist strikes a real word first
(*move*, *part*) and spells the rest, and the lattice only offered cuts at sound boundaries
(*par-ti-cu-lar*) and never a word-sized first stroke. The new `stemmed` pass (a start of the word that
is a placed one-stroke word, then `spelled_remainder` of the rest, 3 / 4 / 4 / 2 ways of one to four
strokes) adds them; a silent *e* before a consonant is optional in the spelling reading
(*move-ment*), and the rest may be a single stroke. The cost is the backups file 110.9 → 131.4 MB
(quotas of 3/5/5/3 were 137 MB, no more useful). 51 rare words whose primary was a join moved to another join.
Not done: the tape cannot show `+`, so a missing join key still looks like a missing outline.

## Interactive lessons, in this repository (2026-11-06)

Lapwing has [Lapwing Lab](https://github.com/CRAZECRAZE/lapwing-lab): its book made interactive,
with a board that lights up for any stroke, drills on a real keyboard, a lookup and saved progress.
`site/` is that for lyk, in the same repository as the theory so the two cannot drift apart.

- **Static and dependency-free.** Plain HTML, CSS and ES modules, no build, deployed to GitHub
  Pages from `main` by `.github/workflows/pages.yml`. Lapwing Lab is a local Node app that needs a
  Uni keyboard over WebHID; a page anyone can open has to read an ordinary keyboard instead
  (Plover's QWERTY chord map, Space as the join key), with clickable keys as the fallback.
- **18 lessons in five parts**, ordered as the theory is learned rather than as the docs are
  written: the board, starting sounds, vowels, ending sounds, folds, first words; the common words
  and sound-alikes; then the join key (endings, prefixes, syllables, every other way in); then
  phrases, punctuation, letters; then the pinky rule, fallback and a practice plan. Each is a
  condensed form of the matching `docs/` chapters, tables over paragraphs.
- **Every outline a lesson teaches is checked against the built dictionary.**
  `tools/site_data.py --check` reads every `[[word|OUTLINE]]` and every drill item and fails if the
  dictionary does not write that word that way. Writing the lessons found real mismatches
  (`careless`, and `lem-on` is not a word), so this is not a formality. CI cannot build the
  dictionary (the corpus is not in the repository), so it runs `node site/check.mjs` (valid
  strokes, valid lessons, words in the committed `site/data/words.json`), and the regenerated data
  is committed with the rule change. `.claude/CLAUDE.md` says so.
- **The key chart is read from `rules/plover.toml`**, not typed, so it is always what the rules use.
- **Progress is per browser** (`localStorage`); nothing is sent anywhere. Chapters are never
  locked, only suggested in order, as in Lapwing Lab.
- Not copied from Lapwing Lab: fix-up drills against a stored history, ghost runs, routines,
  month-end reports. They need a server and a database; the Practice page's "drill my misses" is
  the small version of the first.

## Spelled compounds as a backup (2026-11-06)

`noone` had no `no` + `one` route: the compound direction demanded the word's CMUdict sounds split
exactly into two placed words' sounds, and CMUdict hears *noone* as /N UW N/ (*noon*). `nobody`,
`anybody`, `everyone` and `cannot` were missing for the same reason (a reduced vowel, a collapsed
consonant). The fix is a second, looser test beside it (`Stems::spelled_compounds`): the spelling
must be the two words' spellings joined, both halves common (top 5,000; a half under 4 letters top
1,000), and the consonants (vowels and stress dropped) within one edit of the halves' consonants.
Consonants rather than whole sounds because vowels are what speech and CMUdict reshape; one edit
admits *noone* (an extra `W`) and rejects *father* against *fat* + *her* (two). Backup only: a
primary is untouched, so `lyk score` moves by a rounding (4+ syllables 5.695 -> 5.691 keys per
stroke) from rare words whose best outline was already a backup. Not made a primary candidate:
754 words with a two-stroke primary would save 1 to 3 keys by it, all ranked past 2,600, and a
primary that is a pair of other words' outlines moves whenever either half does.

**The WASM fallback plugin is gone (`plugin` command, `plugin_template.rs.in`, the deployed
`05-lyk-orthographic-fallback.rs`).** He no longer wants it. Measured first: the plugin was only a
consumer of `Rules::resolve`, so `build` output is byte-identical with and without it. The
generator-side spelling reading (`orthography.rs`, `orthographic_paths`) is a different thing and
stays: it builds the syllable-spelled backups for words that *do* have pronunciations (no word
without a CMUdict pronunciation is placed by the generator at all, so "words the rules could not
place" is 410 either way). Turning it off changes 1.31M backup entries (3.86M -> 2.55M), 58,023
words' backup sets, 584 words lose every backup (103 of them in the 20,000 commonest: *done*,
*buy*, *eye*, *owe*, *curious*...), 9 primaries and 143 short forms move, and `score` keys/stroke
goes 5.637 -> 5.658. `Rules::resolve` stays for `resolve`/`lookup`/`explain` and the site; `deploy`
now deletes an old `05-lyk-orthographic-fallback.rs` from the keymux folder. Consequence for
keymux: the plugin's `joins` export is what told keymux that `+` strokes belong to one word, so a
config without it treats each stroke as its own word.

**`*` is the smart undo (2026-11-08).** "In our theory, take over the basic `*` undo." The lone `*`
was never in `rules/reserved/commands.json`: Keymux (like Plover) supplies undo for an unmapped
`*`. It is now defined as `{:undo_or:Control_L(BackSpace)}` (Keymux 137459d): it undoes the last
real stroke and, at a barrier or with nothing to undo, sends Ctrl+Backspace. Same fallback as the
unmapped `*`, but now explicit and the one line to edit to change it. Plain `=undo` kept on
`TK*UPS` (beside `TK*UP`, undo word; free of every word, backup and phrase outline and of any
multi-stroke outline), so there is a stroke for the old behaviour. Plain Plover raises `KeyError`
on `undo_or`, so `*` there needs the `"*": "=undo"` workaround in the Reference. The site engine
reads both as an undo command.

**A solver plugin is back, and it is a different thing (experiment, branch
`experiment/wasm-fallback-resolver`, plan `plans/09-wasm-fallback-resolver.md`).** The removed
plugin re-spelled a miss's sounds; this one finds the word. `src/rules/solve/core.rs` is a
self-contained decoder spliced verbatim into `05-lyk-solver.rs` (no keymux change: the existing
`alloc`/`fallback`/`joins` ABI): every reading of every stroke (all chord covers, the vowel keys as
heard or as spelled, vowel+coda chords, the star as sound or marker, coda orders), pushed as a beam
through a trie of every word's pronunciation and spelling-reading, with lookahead (each node carries
its cheapest word's rarity) and a dense stamped scratch per trie node (no sorting in the beam). Why
each piece is there, measured on `solve --eval` (every Nth backup, outline -> word, as a labelled
set): readings of every bank cover, not the greedy one (`-PBLG` as JH was being skipped: +20
points); a single vowel letter reads only a vowel spelled by that letter alone, as the generator's
`vowel_letters` does (*said*'s *ai* is no `EU`); a spelling-tied chord (`T.ed`) costs 2; finished
readings are thresholded against each other, not against half-matched words (a known outline plus a
second word, `OER/+WEU/+-S/+E` *otherwise*, was pruned); pieces that spell a word are priced as that
word (*part* + *s* is as rare as *parts*). The beam threshold `REL` went 26 -> 10 with no accuracy
change and 26 ms -> 1-2 ms a run; fewer stroke readings (slack 2, 16) loses 3 points, so 4/40 stays.
Rarity 0.5 a doubling and a wrong vowel 6 came out of a coordinate search on `uniform + usage-weighted`
top-1. Result: top-1 85.2% (88.4% weighted by use, 93.9% top-5) over 15,458 backups; in wasmtime
the answers are byte-identical to native on 3,865 outlines, 2.0 ms mean / 6 ms p99, 62 MB of wasm
memory (17.5 MB blob: edges packed to 8 bytes against a table of the few distinct sound masks).
**What it saves, honestly:** keymux already memory-maps a packed cache of each dictionary, so the
3.86M backups were never 0.5-1 GB resident as plan 09 §1 assumed (the live daemon is ~61 MB); the
solver *adds* ~62 MB resident. What it does save: `deploy` ships only the 557,081 backups the solver
does not read as their word (3,307,330, 85.6%, are left to it): 131 MB -> 17.5 MB of JSON, keymux's
backups cache 88 MB -> 12.7 MB. What it adds: any outline that sounds like a word now types it, not
just the 63-or-so per word the generator listed (`TOLT` *total*, `KWEBG` *quick*, both `?` on the
tape before). Known cost: a misstroke with a key missing now reads as some real word (`TAOEPG`
*teabag* for *typing*) instead of its raw keys; reading a stroke one key from an entry is the next
layer. **Undoing the thinning while keeping the solver is safe; undoing the solver while keeping
the thinned backups is not:** 3.3M outlines would go back to typing their raw keys.

**`deploy` ships no backups (the solver replaces them).** "This entire plugin is to REPLACE that
system": the thinned file still shipped 557,081 backups, the ones the solver reads as another word.
Measured, they are mostly rare-word ambiguity: 74% are words rarer than rank 20,000, 3,522 are words
of the 1,000 commonest (an outline the rules give two words equally, `PO/+-R/+-T/+-S` *ports* or
*parts*). Every word keeps its primary and its other entries, and ~85% of its generated ways in
still type it through the solver, so none is shipped: `deploy` deletes `02-lyk-backups.json` from
the keymux folder, and the 18-minute thinning pass is gone with it. `build` still writes the full
backups to `out/lyk`, marked "not deployed", as the solver's test set and the lookup catalogue.
**If the solver is ever removed, `deploy` must ship the backups again**, or every multi-stroke way
into a word other than its entries types its raw keys.

**The solver, second pass (prefix chords, right-hand vowels, misstrokes, carrying a known outline
on, deterministic packing).** An ex- probe (89 strokings of 25 ex- words) found that `KP` folded
into a first stroke read 7/22: the rules' `[[prefix]]` chords were never packed. They are now,
read on a run's first stroke only, at cost 1 (20/24). It also found vowel entries whose keys reach
into the right hand (`ER` is `UR`, `ER.ir` `EUR`) filed under their vowel keys alone, so bare `U`
read ER for free; they are now vowel+coda chords. A stroke one key from a known one-stroke outline
reads as that outline at cost 4 (the tape: 776 of 3,595 labelled misses were one key off what was
struck next). A known outline also enters the trie where its word's sounds end, so `AUGS/+AOEUPBG`
carries *audition* on to *auditioning*. Tried and dropped: a vowel letter struck as its long sound
(`AOEU` for *i*) lost 0.3-0.5 points at every cost. Two bugs in packing, found because the deployed
plugin and the read-back model disagreed on 7 of 3,865 outlines: the two-stroke suffixes were
written in hash-map order (every build a new blob, so a new plugin compile in keymux), and the
generator's `I` missed its lowercase rank (*I* priced as the rarest word). Both fixed; `deploy`'s
blob and one packed from `out/lyk` are now byte-identical, and wasm matches native on all 3,865.
Result: top-1 86.7% (90.1% weighted by use, 94.8% top-5, 92.3% for the 2,000 commonest words);
the tape 9.0% -> 10.8%; 2.3 ms mean in wasm; `deploy` 27 s with no backups shipped.

**Hard suffixes are starred; a struck stroke is used; *probable* (2026-11-08, from his typing).**
He turned the suffix sheet off: a hard `+-D` = `{^ed}` entry overrides the solver. The sheet now
writes each chord with `*` on its first stroke (`+*D` `{^ed}`, `+*EUZ/+-PL` `{^ism}`), the hard
suffix; the plain chord is the solver's (a cheap suffix reading among the stroke's others), and a
starred chord inside a run is forced (never read as sounds). `rules/suffixes.toml` stays plain;
the site's engine lists both chords. *probable* could not be typed as a run at all (`PROB/+ABL`,
`+-BL`, `+AEBL` all gave *probably*): skipping *probably*'s final IY cost 1 like a schwa, and its
spelling path skipped the final *y* the same way. Now only a reduced vowel (AH, IH, ER unstressed)
is cheap to skip, any other costs 3, and a word's last vowel 2 more unless reduced (sounds) or an
*e* (spelling, often silent or reduced); `PROB/+ABL` reads *probable*. His rule, "adding an e
should force it to use it": every stroke must match a sound of its word (or be a suffix chord or
known outline); measured a wash on backups (87.3% vs 87.1%) since generated outlines never carry a
throwaway stroke, kept because it is the behaviour he asked for. A vowel struck as a letter the word
does not spell it with went 3 -> 5, the biggest win of the round (86.3 -> 87.3%); misstroke 4 -> 5
re-tuned with it. Top-1 87.4%, 91.2% weighted by use, the tape 10.8%. `TK*UP` (undo word) does not
take back a whole solver run: undoing the run's translation restores the partial it replaced, so a
whole-run undo needs keymux's `take_back` to keep going through the restored partials (not done).

**Three rules, in order, for a word family (2026-11-08, from "PROB/+-BL is probable, PRO/+-BL is
probably: inconsistent").** He asked for a table written as the design and the solver changed until
it holds: `a_word_family_follows_three_rules` in `src/rules/solve/mod.rs`. The rules: a brief is its
word; a known word plus ending chords that spell a real word is that word, ahead of every cost
(neutral on the eval, 87.4 -> 87.3%); otherwise the sounds. Tried and dropped, measured per chord:
"a run ending in a suffix chord ends in that suffix" lost on every suffix chord (`+AOE` -51, `+-L`
-45, `+-S` -26 of 3,865), even bounded to readings within 2 of the best (-0.5 top-1, -0.9 weighted):
lyk's own outlines use those chords as plain sounds. Two bugs found on the way: only the 16 cheapest
finished readings were carried between strokes, ranked before the not-a-word penalty, so cheap
nonsense (*pro* + *able*, *from* + *able*) crowded out *probable*; they are now ranked with it. And
pieces that spell a word were priced as that word even when cheaper than the pieces (*thi* + *s* =
*this*, beating *these*); a composition now costs at least its pieces, and *y* + *s* is *-ies*.

**Toward 100%: what the misses are, and six fixes, each with a test first (2026-11-08).** The
3,944 misses of 30,916 (87.2%) sorted: 59% gave a *more* common real word (*trash* for *thrash*,
mostly right without context), 28% a rarer one (pure errors), 12% junk stitched from pieces
(*inc* + *airport*). So 100% is not the goal; ~93% is about the ceiling here, and context (the word
before) the lever beyond it, which needs keymux to pass it (not done: the plugin stays pure). The
costs were re-swept one step each way: all within ±0.2, so the gains are structural. In order:
a known outline goes on into a longer word **spelled** from it, lined up by letters, not sounds
(*liquid* IH, *liquidation* AH; +79). A misstroke guess (one key off) no longer takes a struck
outline's precedence (`SKRAEPL/+-Z` was *cream* + *s*; +52, none lost). Each `+*` ending a run steps
one word down, the star ladder's meaning, where it was read as a misstroke of `-F` *of* (*fightof*;
25/48 ladder outlines right against 4). `+*T` (*-th*) has no forced form, since its own chord is
starred and is also the TH sound: the sheet no longer holds it and the solver reads TH or *-th*
(`H/+E/+HR/+*T` *health*; +46). A silent final *e* struck as an *e* (EH or IY only, not a schwa
every vowel key reads) spells the word at 2, not 3 (*dance*, not *dancer*; neutral on top-1, +0.1
weighted, kept because it is the rule he asked for; at 1 it lost 0.5). The beam 256 -> 512: +0.6
for +1 ms (3.2 ms mean, 9 ms p99 in wasm, answers identical to native); 1024 gave 0.1 more for
13 ms more, and a wider `REL` only cost time. Top-1 88.4%, 90.5% weighted, top-5 96.2%.

**A tie goes to the commoner word (2026-11-08).** Rarity is rounded to whole points, so homophones
tied and the reading found first won: *ate* for `AEU/+T`, *tap* for `TA/+P`, *baring* for
`PWO/+-R/+-G`. Ties now go to the commoner word: the 2,000 commonest 92.5 -> 93.7%, weighted by use
90.5 -> 91.1%, the rare band down, top-1 88.4 -> 87.7%; kept, since he means the commoner word more
often than not. It exposed two ties the order had hidden. *problem* tied *probably* on `PRO/+-BL`
(dropping AH + M against IY): skipping a word's final consonant now costs 1 more, the same idea as
its last vowel (no change on the eval, the family table holds). And *tv*, which the pronunciation
data also says as *television*, took that word's sounds: a pronunciation with more sounds than
twice the word's letters plus one is an abbreviation said in full and is not matched. Tried and
reverted: *c* read only as K where English keeps it hard (`SO/+UP` was *couple*, "so-up"):
87.7 -> 87.0%, since the generator's spelled backups write hard *c* as `S` too (`SOPL/+E` *come*).

**A big chord's plainest readings first; a left-hand stroke's consonants in any order (2026-11-08).**
The misses file now says where the word itself came (`2:7`, or `-` past the top five): 27% of
misses were exact ties, 21% one point behind, 32% not in the top five at all. In that last group,
outlines ending in a left-hand stroke (`KUR/+STKPWHR` *curls*): a big chord has hundreds of readings
of equal cost (`STKPWHR` as J DH P, J F HH, ...), ordered among themselves by sound id, so the cap
of 40 cut the plain Z L. Readings of equal cost now go fewest sounds first, and a left-hand stroke
alone after the first is the word's consonants in any order, free (the left bank strikes Z before L
whatever the word says). 346 fixed, 39 lost: top-1 87.7 -> 88.7%, weighted 91.1 -> 92.2%, the
2,000 commonest 93.7 -> 94.9%, top-5 96.0 -> 96.9%.

**The plugin carries every word's taught outlines (2026-11-08).** A new eval, `solve --taught N`,
reads the outlines the rules teach the N commonest words (`explain`'s "ours", two strokes or more,
not an entry's): 93.3% for 10,000 words, and the misses were a regression against the old backups,
which held every one of them: `WAUT/+-R` taught for *water* read *wait* + *-er*, *breaking*
*braking*, *greater* *grater*. The blob now holds each lexicon word's taught outline and homophone
variant as known outlines (an entry's outline stays the entry's; a shared one goes to the commoner
word), and the first rule widens: a brief or a taught outline struck whole is its word, ahead of a
known word plus endings. Taught outlines 93.3 -> 98.6% (the rest share an outline with a spelling
variant, *theatre* and *theater*); backups 88.7 -> 88.8%. Blob 20.2 -> 21.4 MB, wasm 78 MB,
3.4 ms mean / 9.6 ms p99, identical to native.

**Sticky plus: hold `+` across strokes (2026-11-08, from "hold + during multiple strokes").** He
wanted `+` held down through a word's continuation strokes rather than struck in each, as a mod of
lyk's own, keymux staying a generic engine. keymux gained one generic plugin hook,
`send_early(held, stroke)` (asked whenever a key comes up with others still down; non-zero sends
the stroke now, exactly as a `{:firstup}` entry does, the held keys going with the next), and a
plugin may now leave out `alloc`/`fallback` (a mod that reads no words). lyk's mod,
`rules/reserved/sticky-plus.rs`, deployed as `06-lyk-sticky-plus.rs`, answers it: send when `+`
(bit 23) is the only key still down. Each stroke goes as it is struck, `+` part of it; output is
not held back until `+` is let go, since the solver already re-reads the run on every stroke and
holding text back would hide what it reads. Named for how the key is used; "latch" was the other
candidate.

**Lock (`+` alone) and the late star (`+*`) (2026-11-08, his design).** `+*` now puts the star on
the stroke before (`+-T` then `+*` is `+*T`), in place of the star ladder's "one word down", which
he dropped. A tap of `+` alone locks in what the run types so far: the strokes after it are read as
going on from that text, a first piece already struck (cost 0, never rewritten), so the whole is
scored as what it spells: a known word, a real spelling (`HRAOBG/+/+UP` *lookup*), a known word
and endings (`PROB/+/+-BL` *probable*), or neither. Locks stack. The incremental reading is keyed
by the locked text too. `Stroke::parse` and the plugin's parser now take `+` alone (keymux renders
the join key alone so). Backups 88.8% unchanged. Retroactive join was considered and left out.

**`lookup` from a cache (2026-11-08).** A lookup took about 2.1 s, and the solver was not why: the
data load was. It went to the pronunciations and gold dictionaries (0.6 s with the frequency list
and bigrams, which a lookup never reads), reading `out/lyk` back (0.6 s, mostly the 130 MB backups
file) and reading that same file again for the backups list (0.5 s), indexing 283,605 entries
(0.2 s) and freeing it all at exit (0.1 s). Now the first lookup after any of those files changes,
or after the program is rebuilt, loads them as before and writes `out/cache/` (`src/lookup_cache.rs`):
gold, pronunciations, entries and each word's cheapest entry in one binary file, the backups sorted
by word in another that a lookup reads a word at a time. The key is the size and modification time
of the program and of every file the data came from, so a stale cache is never read. The solver's
blob is read on its own thread from the start, the indexes are built side by side, and nothing is
freed at exit. A lookup now takes about 0.13 s (0.16 s when it reads strokes with the solver), with
the same answers byte for byte on 630 sampled queries. Only `lookup`, `resolve` and their
aliases use the cache; `--rebuild` and every other command load as before.

**Giant words from morphemes (2026-11-08).** Monkeytype's `english_450k` is mostly words no lexicon
holds (79.5% have no pronunciation; of its 297,429 words of 8 letters or more, most are a known
word with prefixes and suffixes on). `rules/morphemes.toml` lists 36 prefixes and 32 suffixes by
their ARPAbet sounds; the solver puts them in its trie after the words and reads a run as prefixes,
one word, suffixes. A morpheme costs 4 and joins for 1 (a piece's join is 10), and a word after a
prefix joins for 1. Measured with the new `solve --giant FILE` (2,000 of those words that split so,
each piece struck as the rules teach it): top1 10.8% -> 80.8%, top5 52.8% -> 92.0%; backups 88.8%
unchanged (3,468 -> 3,470 misses), taught outlines 98.5% unchanged, compounds 40.5% -> 40.0%. Wasm
answers identical to native, 4.0 ms a call. What it took to keep the backups whole, each found in
their misses (`morphemes_go_only_where_they_build_a_word`):
- every consonant of a morpheme struck, an unstressed vowel droppable but not the only one (`UD`
  was *hood*, *toolshed* was *tools* + *hood*); keeping a plural's last vowel too cost 4.6 points of
  giant words, since the rules fold it (`TPHUSZ` *-nesses*), and was dropped;
- no morpheme on a word under 4 letters (*a* + *less*, *are* + *ity*), no suffix chord after a
  morpheme or suffix morpheme after a chord (*wretched* + *ness* + *s*, *micro* + *en*);
- a reading built of morphemes that spells no lexicon word pays 4 (0: 84.2% giant but 29 more
  backup misses; 6: 76.5%), so *goodness* beats *goodnesses*;
- the beam never walks into a morpheme that could not follow the piece before (each trie node
  knows whether a word, prefix or suffix ends below it): without that, suffix paths after *the*
  crowded *thinking* out of a four-stroke run. A morpheme's share of the per-node lookahead is
  floored at 8 (6 lost *thinking* again; 12 cut giant words to 22%).

**A faster solver, the same answers (2026-11-08).** Profiled on 3,683 outlines (backups' misses,
giant words, locks, late stars), nearly all the solver's time went to stepping beam positions
through the trie's edges, and that was waiting on memory: each edge read its child's lookahead and
what ends below it from arrays indexed by a node number that had nothing to do with where the edge
sat, and the working memory kept four arrays per node. The packer now numbers the nodes breadth
first, a node's children together in edge order (edge `k` leads to node `k + 1`; blob version 10),
and the decoder keeps one sixteen-byte record per node (its first child, its lookahead, what ends
below it, the edge into it) and one slot of working memory per node, so stepping a position reads
one stretch of memory. Answers byte for byte the same (native and wasm), backups 88.8% unchanged.
Native 3.3 -> 1.9 ms a run; wasm 4.3 -> 2.7 ms a call (p50 3.6 -> 2.3, p99 13.0 -> 7.8, max 18.8 ->
11.6), 84 -> 88 MB of wasm memory.

Then, still the same answers: a step puts its candidates straight into the beam it builds (no list
of them first) and the beam's lists live in the working memory; a position none of whose children
is within the beam's limit is not skipped through (each node knows its cheapest skip); the 23
misstroke outlines are looked up once a stroke, not once per finished reading; the table of
spellings is searched from the top 16 bits of the hash (it was a binary search of 200,000 entries,
one cache miss a probe, for most finished readings each stroke); `keep_ends` spells a reading out
only when it has two pieces or a morpheme. Loading the model read 157,446 known outlines and 65,000
words into a heap allocation each and two hash maps keyed by them; the texts and outlines now sit
end to end in one buffer each, found through open-addressed tables of ids (56 -> 21 ms natively).
Wasm, 3,683 outlines each one call: 2.7 -> 2.1 ms a call (p50 1.7, p99 6.3, max 9.2); keymux's
pattern, each run fed stroke by stroke (13,568 calls): 1.20 -> 0.57 ms a call (p50 0.60 -> 0.27, p99
7.3 -> 3.5, max 12 -> 6); the first call, which loads the model, 60 -> 37 ms; wasm memory 84 -> 80
MB. Native 1.9 -> 1.4 ms a run.

Last, for wasm (keymux compiles plugins at `opt-level=2`, which left the beam's offer a call of its
own, 14% of the time): the few small functions of the hot loop are marked `#[inline]`; a node's
slot of working memory holds only where it sits in the beam's list of positions (8 bytes, not 16),
so the list is the beam and the slots shrink by half; the trie's big tables load a row at a time
from the blob, not a field at a time. In all, against 1e7e3c2: wasm 4.4 -> 2.0 ms a call (p50 3.7
-> 1.7, p99 13.1 -> 6.0, max 19 -> 9); stroke by stroke 1.21 -> 0.56 ms (p50 0.61 -> 0.27, p99 7.3
-> 3.4, max 11 -> 6); first call 61 -> 35 ms; wasm memory 84 -> 72 MB; native 3.4 -> 1.4 ms a run.
Tried and dropped: matching the root's children once a step for every position at the root (wasm
7% slower), remembering the rarity of ranks seen (a logarithm is 14% of loading in wasm, but few
ranks repeat), validating texts with `from_utf8` before the lossy read (no change), and returning
early from `keep_ends` when it has 16 readings or fewer (it rarely has).

**Giant words and compounds: what a built word may be, a folded plural, spelling at the seams
(2026-11-08).** The 385 misses of `solve --giant` (2,000 words), sorted by cause, and the fixes
kept, each measured on every eval:
- *The word and its chords spell a word.* `APB/+TAOE/+KOPB/+SREPB/+-GS/+-L` read *anti* +
  *convention* + `+-L`, *anticonventionly*, priced as a built word (4) like *anti* +
  *conventional*. A built reading now holds the word and its suffix chords to what a stem and
  chords alone are held to (they must spell a lexicon word), and after the word's first suffix
  only suffixes may follow (*curry* + *-ation* + `+-FT`). One that breaks it pays 4 and 6. Giant
  80.8% -> 83.8% (paying only 6: 82.5%); backups unchanged.
- *A folded plural.* A lexicon word whose plural the lexicon lacks, struck with the plural on its
  last stroke (`A/+PWAPBD/+-PB/+PHUPBTS` *abandonments*, `STOP/+OEFRZ` *stopovers*), read as the
  word with an S it does not have (6), 1 cheaper than the built *abandon* + *-ments*. A stroke
  with `-S` or `-Z` is now read also as its other sounds and then *-s*, which the word they end
  takes, for 1, as the `+-S` chord would (the fold is a mark at the end of a stroke's reading, so
  it shares the reading's walk; the positions that reach it emit their words with the plural on).
  A word and a plural that spell no word are priced as built (4), not 6. Giant 84.0% -> 85.0%,
  backups 3,470 -> 3,453 misses, compounds 40.1% -> 42.9% (their misses were full of
  *brownouts*, *cottonwoods*, *snapdragons*). At 0: 84.4%, 3,478 misses; at 2: 84.0%, compounds
  39.5%. A Z folds only after a voiced sound: on the tape `SHAEPZ`, `TAEBGZ`, `PHAEBGZ` had turned
  from *shape*, *take*, *make* (what was struck next) into *shapes*, *takes*, *makes* (giant
  85.8% -> 85.7%, tape 335 -> 339 of 3,596; before all this, 340).
- *A morpheme by its spelling.* `KHAOEURBD/+TPHESZ` (a taught outline of *childishness*, `TPHESZ`
  being *-ness* letter by letter) read *childish* + *-nesses*. Morphemes now go in the trie by
  their spelling too, as words do (every sound struck, 3 more): backups 3,452 -> 3,432 misses,
  every *-nesses* miss gone. That made a surcharge on folding the Z of `-SZ` (tried at 1 and 2, to
  keep `TKPWAO/+TK/+TPHESZ` *goodness*) unneeded, and giant words better without it (85.2% ->
  85.5%).
- *A chord that writes a suffix morpheme is that morpheme* (`+EUFT` *-ist*, `+AEUGS` *-ation*,
  `+-PLT` *-ment* and 8 more): *absolute* + *-ist* + *-ically* could not be read, since `+EUFT`
  read as the chord (1) took the trie position from the morpheme (5) and no morpheme may follow a
  chord. Now suffix morphemes may follow such a chord, chords still may (`KAEUR/+-LS/+-PBS`), and
  a built reading counts it as a suffix. Giant 85.0% -> 85.3%.
- *Spelling at the seams*: *-s* is *-es* after `s x z ch sh` (*anticlimaxs*), *-logy* takes its
  *o* (`+OL/+SKWREU` is the *-logy* chord: *accidentlogy*), `-ic` + *-ly* is *-ically*, a *y*
  stays before *-ship* (*actuariship*).

In all: giant 80.8% -> 85.7% top1 (92.0% -> 93.0% top5); backups 88.8% -> 88.9% (3,470 -> 3,433
misses); taught 98.5% unchanged (the same 78 misses); compounds 40.0% -> 42.9% (53.1% -> 55.6%);
the tape 9.5% -> 9.4% (340 -> 339: `KRAO*ERS` now *careers*, not *increase*). Wasm answers byte
for byte native on 6,000 outlines whole and 19,462 calls stroke by stroke; 2.0 ms a call and 0.62
ms stroke by stroke, as before; the first call 35 to 39 ms, as before; 72.4 MB.

Left: 287 giant misses, 147 with the word in the top five. Most are a commoner word read as well
(*asked* for *acid*, *adopted* for *adapted*, *abatement* for *abetment*: a rare stem pays its
rarity, a morpheme 4 and a built word 4 more); 13 are *-ical* struck `EUBG/+-L`, which reads
*-ically* (`+-L` is the *-ly* chord, and *acrobatically* is the likelier word); spelling variants
the lexicon spells otherwise (*advertize*, *mediaeval*, *levelling*); a silent *e* kept at the seam
(*ableism*); a struck *-nesses* read as a known *-ness* word (3). Compounds: the eval's words are
the commonest past the lexicon that split into two lexicon words, and most of its misses are names
and misspellings (*chanice*, *sherrif*, *lieing*) read as the real word they sound like. A wider
beam (`LYK_SOLVE_REL=20`) adds 3.8 points of compounds' top5 and nothing of top1: a compound's
join is refunded only at the end, so one can fall out of the beam, but when it is kept it still
mostly loses to a real word.

**The word before the run re-ranks the solver's readings (2026-11-08).** Most of the solver's
remaining misses on near ties are words that sound alike (*know*/*no*, *were*/*where*), which only
the text around them can tell apart. keymux is gaining a generic plugin export, `context(ptr,
len)`, called before each `fallback` with the text typed just before the run (its last 256 bytes,
empty after a wall), and `init()`, called once after load. The plugin now exports both. The last
word of that text (`<s>` after `.` `!` `?`; none after other punctuation, after nothing, or for a
word that may be cut) scores each reading's first word by its pointwise mutual information in the
web bigram counts already in `data/frequency/bigrams_en.txt` (286,358 pairs, cut at 100,000): a
listed pair by its own count, an unlisted one as if seen 50,000 times but never above 0 (so only a
pair of common words the list would have held counts against). The score moves the cost by 0.3
points a bit, to a tenth of a point, capped at 4 either way, and only within the three rules (a
whole taught outline, then a known word plus endings, then sounds); whether a reading clears the
floor goes by its own cost. All logarithms are taken by the packer: the decoder adds integers, so
wasm answers exactly as lyk does. Blob version 11.

Measured with the new `solve --context N` (the five books in `data/corpus`, each word that has
backups struck as one of its backup outlines, with the 256 bytes before it; the web counts come from
elsewhere, so the books are a fair test): best reading right 92.1% -> 92.8% on the second half of
each book (3,747 won, 1,399 lost, of 337,376), 92.1% -> 92.9% on the first halves the weight was
set on. Tuned on the first halves, every second word: weight, in tenths of a point a bit, 1: +0.4,
2: +0.7, 3: +0.8, 4: +0.7, 5: +0.5 (and, with the score rounded to whole points, 8: 0, 10: -0.8;
whole points peaked at +0.7); a cap of 2 points lost 0.1, 4 and 6 the same; a smaller cap on
penalties alone changed nothing; the unlisted pair taken as 10,000, 25,000 or 100,000 times lost
0.1 against 50,000, and no penalty for unlisted pairs at all lost 0.2. Most wins are homophones (*know*
over *no* 848, *were* over *where* 775, *off* over *of* 543, *some* over *come* 440); most losses
are pairs the one word before cannot settle (*no* over *know* 200, *one* over *won* 181, *his* over
*has* 128). The ceiling is low: 92% of the books' words were already right, 98.7% are in the top
five, and most of the rest are misreadings of the sounds (*her* read *hader*, *or* read *are*), not
homophones one word before could settle.

No context changes nothing: backups 88.8% (top5 96.9%), taught 98.5%, compounds 40.0%, giant
words 80.8%, every misses file byte for byte the same. The table holds 22,032 words (each pair's
first words, and the second words a reading can start with) and 255,620 pairs: blob 23.0 -> 24.6
MB, wasm file 24.8 -> 26.4 MB, wasm memory 72.4 -> 75.4 MB. Wasm, 3,000 outlines each one call
with a context call before it: 2.0 -> 2.0-2.2 ms a call (run to run noise as large); `init` takes
40-50 ms once, then the first call 0.4-0.5 ms instead of 39-42 ms. Answers identical to native on
the 3,000 outlines with no `context` call at all, with an empty one, and on 7,800 outline and
context pairs (raw book text, the eval's own pairs, punctuation, capitals, apostrophes, non-ASCII,
a full 256 bytes of one word). Not done: more than one word of context (no trigram counts), and
pairs inside a reading of several words.

## The name lane: `#/` then a name's outline (2026-11-09)

A name now has a lane of its own beside the ordinary one (the word after `KPA`): the stroke `#` alone,
then the name struck as the rules strike its lowercase word. `#/TKAPBL` is *Daniel*. The user's wish:
a mix of the generated dictionary and the solver, catching names more exhaustively and more
deterministically than the ordinary lane, predictable by sounds or by spelling.

**Order of work, and why.** (1) The dictionary is generated by lyk's own rules for every name: the
outlines lyk already has for the lowercase word, the rules' reading of every pronunciation (plain
and spelling variant), its syllables, and a few lattice paths; a name with no pronunciation gets the
cheapest paths over its spelling (`orthographic_paths` and `spelled_remainder`, the spelled backups'
chunks). (2) Lapwing's outline is borrowed only for a name none of that can strike, in a file of its
own (`03-lyk-names-borrowed.json`), never over a lyk outline. (3) The solver reads what the
dictionary lacks, from a model of the names alone.

**Names.** Lapwing's prefixed and held proper nouns (8,880 texts) and the words Plover and Lapwing
write only capitalized, less plain lowercase words (the file holds *college*) and acronyms (*NBC*):
10,622 names, 7,565 with a pronunciation. Rank is the subtitle count's, among the names.

**Entries** (`03-lyk-names.json`, 92,772; `03-lyk-names-borrowed.json`, 2,685): own outlines 6,845 for
4,649 names, rules 5,951 / 5,179, syllables 42,619 / 6,116, lattice 21,004 / 6,588 (quotas 3, 2, 1
by stroke count), spelled 16,353 / 1,902 names with no pronunciation. 9,424 names have a lyk entry;
1,177 only Lapwing's (mostly more than one word, which are also the lane twice; 91 with a hyphen or
apostrophe; digits, dots); 21 have no way in. 38,240 outlines were skipped as already held by an
earlier source or a commoner name. No entry can shadow a normal one (all start with `#` alone;
asserted against every generated entry and the reserved strokes).

**The solver.** `pack` writes the names as a second, complete model nested after the first (blob
version 12): the same tables, trie code and costs; names ranked by position; no morphemes; no
bigrams; a name with no pronunciation in the trie by its spelling's readings alone. The decoder
takes a run flagged as a name to this model (first written as a run that opens with the bare `#`
stroke; see the stroke-history entry below for how it is flagged now), and nothing else, so the
ordinary lane cannot move: backups 88.9% (top5 96.9%), taught 98.5%, compounds 42.9%, giant 85.7%,
`--context 1` 92.8% (3,751 won, 1,398 lost), the output of `solve --eval/--taught/--compounds/--giant/
--context` equal to the build before it line for line except timing and size. `solve --names 10`
(754 names): struck by the rules' outline of its sounds, first 92.3%, in five 99.3%; by lattice
paths 90.5% / 99.3%; by its spelling 89.3% / 98.3%; with the name's pronunciation withheld from the
model (a name that has none): the rules' outline 54.9% / 80.5%, its spelling 85.6% / 97.8%. Most
losses are homophones (*Neil*, *Neal*).

**Cost.** Blob 24.6 -> 27.4 MB; wasm memory 75.4 -> 83 MB; wasm byte for byte native on 5,199
name runs and 10,800 ordinary ones; ordinary 2.0 ms a call as before, a name 0.1-0.5 ms; `init`
43 ms, first call 0.45 ms.

**The engine (superseded by the next entry).** keymux cannot hand the solver `#` and the stroke after it as one run (the second
stroke is no join), so it gained a generic plugin export, `lane(bits)` (keymux 245ed71, documented in
`docs/plugins/`): lyk's plugin answers true for `#` alone (bit 22). The alternative with no engine
change, `#` held on the first stroke (Lapwing's `#TKAPBL` form), was tried: keymux renders a stroke with
the number bar down with its number keys as digits (`#TPHOE` reaches the plugin as `2340E`, `#TKAPBL` as
`2K57B8`), so the plugin would decode digits, any name struck with only number keys (*Tap*) would be
indistinguishable from the number it also types, and it is a stretch with the first chord. The
separate stroke also matches Lapwing's prefixed file and the user's own `#/` entries. Not built:
letter-to-sound for a name with no pronunciation; a context rule (the web bigrams) for names.

## The name lane reads keymux's stroke history, not a `lane` hook (2026-11-09)

77fe665 made the name lane work through a keymux plugin export `lane(bits)`: a stroke the plugin
named opened a lane, and keymux then asked the plugin about `#/X` as one run. It worked, but it put a
special case in the engine for one theory's one idea, and `#` had to type a `#` of the user's own
when struck alone. The hook is dropped. keymux instead keeps a **stroke history** (the strokes since
the last wall: a key press, typing by hand, a window change; undo shrinks it) and a plugin pulls it
one stroke at a time through two optional host imports, `history_len()` and `history_stroke(k)`
(`k = 0` is the stroke just before the run it is asked about, -1 when out of range or past a wall).
Any theory can build on that, a lane or a mode or anything that depends on what was struck before;
the engine knows nothing about `#`.

**What changed in lyk.** The plugin is asked about the name's strokes alone (`AER/+O/+SPHEUT`, no
`#`), like any run. Before decoding, `fallback` reads `history_stroke(0)`; if it is exactly the number
bar alone (`in_name_lane`: keymux's bit 22, the same stroke `#` that `joins` and the tape carry) the run
is in the **name lane** and is decoded against the names model, capitalized, as before. The
decoder core stays free of the import (it also runs natively for the `solve` evals): the lane is an
argument (`solve_in(.., context, lane)`, `answer_after(.., context, lane)`), and only the plugin's
interface text, compiled for wasm, calls the host. The plugin's one-answer cache (keymux asks about
the same run several times while it looks for the longest match) is keyed by run, context **and
lane** (`AnswerCache`), so `#` then X and X alone never share an answer.

**`#` types nothing.** The stroke `#` alone is now a built-in entry in `01-lyk-commands.json`
(`rules/reserved/commands.json`) with the output `{}`: a stroke of its own that keymux remembers and
that types nothing, so no stray `#` appears before the name. The generated `#/...` name entries are
longer matches and win over it by the engine's longest-match rule, so a listed name is typed from the
dictionary and an unlisted one reaches the solver with the `#` behind it in the history. The user's
own `00-user.json` must not map `#` itself (a `"#": "#"` entry shadows the silent one and types a `#`
before every name, though the lane still works); a literal `#` takes a stroke of its own such as `#/#`.

**Measured.** The names eval strikes the name without the `#` and passes `lane` (`solve --names 10`,
`solve --name OUTLINE`, a third `lane` field on a `solve --answers` line): 92.3% first / 99.3% in five
by the rules' sounds, 90.5 / 99.3 lattice, 89.3 / 98.3 spelling, 54.9 / 80.5 and 85.6 / 97.8 with the
pronunciation withheld: the same as with `#/` in front. The ordinary lane did not move: the
miss lists of `--eval 125`, `--taught 10000`, `--compounds 2000`, `--giant` and `--names 10` are
byte for byte those of 77fe665 (backups 88.9% / 3,433 misses, taught 98.5%, compounds 42.9%, giant
85.7%, `--context 1` 92.8%: 3,751 won, 1,398 lost). wasm byte for byte native on 18,903 runs (3,000
ordinary, 7,800 after a context, 8,403 in the lane, and the same runs with other strokes in the
history: not the lane). Blob 27.4 MB, wasm 29.2 MB, memory 84 MB, `init` 41 ms, first call 0.4 ms;
1.9 ms a call for an ordinary run (as before), 0.7 ms mean for a name run.

**Not changed.** The names model, the generated `#/...` dictionary files (they keep their `#/`
keys), the sources, the page on the site (rewritten for the new reading). Limits: the lane lasts for
the run struck right after the `#`; a wall between the `#` and the name (a key press, a window change)
ends it, so the name is then read as an ordinary run; a keymux without the history imports cannot run
the plugin at all (it declares them).

## One stroke per punctuation mark, command and modifier chord (2026-11-15)

Asked: "there are way too many ways to type the same punctuation. I just want the main shortest ways.
I will never need more than one way to type each punctuation or miscellaneous thing." Before, the
period had 30 strokes, the comma 14, the question mark 11, a space 5, and Emily's modifier file
typed the same shortcut from up to eight chords (an extra `T` or `P` beside the digit bits, an `E`,
`U` or `EU` the generator ignores).

**The rule.** Every distinct output in `rules/reserved/*.json` has exactly one outline. Outputs are
compared by their text, so `{^-^}`, `-` and `{-^}` are three outputs with a stroke each, and
`{:firstup}{#Left}{^}` is not `{#Left}`. The survivor of a group is, in order: (a) the outline struck
most in the real tape (`steno-tape.txt`, about 200,000 strokes; a two-stroke outline counts as the
pair), (b) else the fewest keys, (c) the fewest strokes, (d) the lowest ergonomic cost, (e)
alphabetical. The tape decided 19 of the 27 groups in the hand-written files, and nine times the
tape winner is not the shortest (`TP-PL` over `-FP` for the period, `KW-BG` over `-RB`, `KW-PL` over
`H-F`, `H-PB` over `H-B`, `SP` over `S-P`, `SKW-BGS` over `R*R`, `SP-LS` over `^`, `KA*RT` over
`KR-RT`, `HR-PS` over `SW-BS`). One group crossed files (`{^^}`: `SP-S` in commands, `TK-LS` in
punctuation): `SP-S` stays. Emily's file: 1,320 groups, nine of them decided by the tape.

**What changed.** commands 87 to 81, punctuation 200 to 117 (65 marks and the 52 glued letters),
Emily's modifiers 5,475 to 1,665 (111 base chords times 15 modifier combinations); reserved outlines
5,762 to 1,863. `emilys-modifiers.py` keeps its full generator; `regenerate.py` now collapses each
output to one stroke (the module's `PREFERRED` list where the tape beat the shortest, else fewest
keys) and reproduces the committed file exactly. `every_reserved_output_has_exactly_one_outline`
fails if a second outline for an output is added to any of the three files. Kept because something
refers to them: `#` (the silent name opener), `PHRUP` and the other overlay, tape, keyboard, lookup
and engine controls (one outline each already), and `PW-FP` (the user's `00-user.json` also maps it).

**The freed strokes.** The build gives them to words and phrases: 62 words changed their best
outline (for instance `fall` `TPAUL` to `TPAL`, `family` `TPAL` to `TP-L`, `required` `R-RD` to
`R*RD`, `multiple` `POUPL` to `P-PL`), nine words that needed two or three strokes now take one,
15 phrases came in on freed strokes (`-FP` is now "up of", `-PLT` "am the") and 8 lost theirs.
Words and phrases with a one-stroke outline 46,279 to 46,294; total strokes 96,925 to 96,922. The
old extra period strokes are no longer periods: striking `-FP` types what the dictionary says.

**Measured.** `solve --eval 125` backups 88.9% top-1 (unchanged; weighted 92.2 to 92.3), `--taught
10000` 98.5% (unchanged). README keys per stroke by frequency, three-syllable words 4.67 to 4.65.

## The join key moves to the left index finger; the left star is gone (2026-11-15)

**What changed.** The join key `+` moved from the left pinky (physical `Q`, drawn as the top half of
the `S` key) to the left index finger, on the physical keys `T` and `G` (the inner column, where the
left star keys were). The left star is removed: `*` is now only on the right index (`Y` and `H`). `Q`
is plain `S` again: `S-` is a tall key pressed by `A` and `Q`, as in standard steno. The pinky `+` is
gone (one `+` only). On the board diagram `+` is its own tall column, two finger rows high like the
star, between the left-hand block (the `H-`/`R-` column) and the star column. **Notation and the
theory do not change**: `+` is the same join key (stroke bit 23), `+X` strokes read the same, and no
rule, brief or dictionary entry moved.

**Why.** The pinky was slow for a key struck on most continuation strokes (every stroke after the
first of a long word carries `+`, and in sticky-plus it is held across a whole word). The left star
was nearly unused: on the author's tape 94% of star strokes are a bare `*` (undo), only 3% chord a
left index key and 2% a right index key, so the left star's second position bought almost nothing.
`+` goes on the stronger finger, in the place the unused left star freed.

**The keymux config.** `extra_keys: ['+']` and `join_keys: ['+']` as before; `layout_overrides: {
"*": Key(KC_Y), "+": Key(KC_T), "+|G": Key(KC_G) }` (star on the right index only; `+` on `T`, with
`G` an alias for the same slot); `overlay_overrides: { "+": ColumnBefore("*") }` for the diagram.
The `"SLOT|KC"` alias entry and the overlay `ColumnBefore(...)` placement are generic keymux
capabilities, not lyk rules.

**Where the layout lives in this repo.** The site: `site/js/boardgeom.js` (the board: `S-` tall, a
new tall `+` column, everything right of it one column over), `site/js/steno.js` (`QWERTY`: `T` and
`G` press `+`, `Y` and `H` press `*`, `Q` and `A` press `S-`), `site/js/hid.js` (the Uni's left star
levers `*1`/`*2` press `+`, `*3`/`*4` press `*`, both halves of the Uni's S press `S-`; the "top S is
the join key" option is gone), the key hints, the Try-it pad and the lessons. The terminal keys
column (`src/view.rs`) shows `T` for the join key and `Y` for the star.

**The ergonomics model is unchanged.** It already priced the star on the right index only (`H`/`Y`)
and excluded the join key from every term, so where `+` sits changes no cost and no outline. `S-` is
still priced at `A` only; that `Q` also presses it (a cheaper reach next to a top-row ring key) is
not modeled, deliberately: `A` is where `S` is typed, and modeling `Q` would move outlines for a
choice the typist may not make.

**What regresses if undone.** The site board, the key maps and the lessons all have to move back
together; `site/keymap.test.mjs` pins the keyboard map against the board geometry.

## `got` and `find` are no longer pinned briefs (2026-11-16)

**Decision.** `got = "-GTD"` and `find = "-FPBD"` are removed from `rules/briefs.toml`. The generator
writes them again: `got` is `TKPOT`, `find` is `TPAOEUD` (the outlines the same words had before the
brief pass, bar `got`, which was `TPWOT` and is now `TKPOT`).

**Why.** The typist found both hard to press: `-GTD` puts two pinky keys in one row (`T` and `D`,
the "same-finger double") after a ring-to-pinky move, and `-FPBD` adds a ring gap and the stretch key
`D`. `cargo run -- ergonomics` agrees: `-GTD` costs 431 and `-FPBD` 418, against 168 for `TKPOT` and
167 for `TPAOEUD`, with no transition and no gap. The briefs saved two to three keys each; the
ergonomic cost was two and a half times the outline they replaced.

**What changed.** 27 words and phrases changed their shortest outline (`got`, `got a`, `have got`,
`we got`; `find`, `finding`, `finds`, `finder`, `will find`, `find the`), plus a few that took a
freed stroke (`fide`, `fido`, `fireside`, `missy`, `untried`). README table values moved by a
hundredth. Lesson 2's drill and the briefs and syllables Reference pages name the new outlines.

**Left alone.** The other briefs from the same pass (`found`, `liked`, `believed`, `thing`,
`thought` ...) are unchanged: only these two were reported as hard to press. Several end in the
same `-D` stretch key, so they are the next candidates if they feel the same.

**What regresses if undone.** Put the two lines back in `rules/briefs.toml` (`got = "-GTD"`,
`find = "-FPBD"`), rebuild, and regenerate `site/data/`.

**Update (same day, "A dropped sound must pay" below).** The generator's `got` was `TKPOT`, a `G`
weakened to `TKP`, which is the kind of drop the typist dislikes; his own reading of the word is
`G O T`, `TKPWOT`. `got` is pinned again, now to `TKPWOT` (the whole `G`), and `find` to `TPAOEUD`
(F, EYE, D; the N of *find* is not keyed and that is fine), which is what the generator chose, so
a later change to the generator cannot move it. Neither is `-GTD` or `-FPBD`: both were hard to press.

## A dropped sound must pay: faithful onsets (2026-11-16)

**The complaint.** "I really don't like that you are dropping sounds in G- and J- and (cluster)
etc. ... *graph*: why is it harder to hit and less intuitive?" The rules read *graph* as `TKPWRAF`;
the deployed outline was Plover's `TPWRAF`, a `G` with no `K`, a gappy chord harder to hit than
the solid `TKPW` block. *grab* was `RAB` (no `G`), *green* `RAOEPB`, *great* `RAET`, *got* `TKPOT`.
Cause: every gold outline competed on cost, and fewer keys always wins within a stroke count, so a
sound-dropping candidate beat the faithful one whenever it was free.

**The principle.** *A sound at the start of a word is never dropped for free; the end of the word
may be.* An outline is **faithful** (`Rules::faithful`, `src/rules/faithful.rs`) when every key of
the word's first onset (as the tables write it, clusters included: `g` `TKPW`, `j` `SKWR`, `gr`
`TKPWR`) is down in the first stroke's left hand. Containment only; vowels, star, extra keys and
the right hand are not checked, so `find` `TPAOEUD` (no N) is fine. A first version also checked
the last coda: it made `find` `TPEUPBD`, `kind`, `end`, `went`, `world` and a thousand more words
heavier on the hand (1,135 top-1,000-weighted words with a worse gap or stretch term) for no gain
against the complaint, and was dropped. The rules' own reading is faithful by definition.

**The rule** (`enumerate_candidates`, step 5b; `settle` for family shapes). An unfaithful gold
outline is a candidate only if it **pays for itself**: (1) it takes fewer strokes than every other
candidate the word has (so `graph` `TPWRAF` against `TKPWRAF`, both one stroke, loses); or (2) the
word's rank is below `faithful_exempt_rank` in `rules/plover.toml` (550); or (3) a literal or named
source in `rules/briefs.toml` pins it. A family member past the rank is offered at its root's shape
only if that shape is faithful.

**Pins.** `got = "TKPWOT"` and `find = "TPAOEUD"` in `rules/briefs.toml`, the typist's own
outlines (see the `got` and `find` entry above). `find` is what the generator already chose; `got`
is not (it chose `TKPOT`).

**The sweep** (full builds from the same data; each row rebuilt, taught set rebuilt from it):

| Exempt below rank | Words, new primary | Share of speech | Strokes/word | Keys/word | Comfort/word | Backups top-1 | Taught top-1 |
|---|---|---|---|---|---|---|---|
| no check (before) | 0 | 0% | 1.009 | 3.280 | 91.0 | 89.1% | 98.5% |
| 1,000 | 1,855 | 1.0% | 1.009 | 3.293 | 91.5 | 88.8% | 98.5% |
| **550 (chosen)** | 1,946 | 1.4% | 1.009 | 3.300 | 92.1 | 89.2% | 98.5% |
| 500 (fails the Gutenberg guard) | 1,961 | 1.5% | 1.009 | 3.300 | 92.2 | 89.1% | 98.5% |
| 300 | 2,036 | 2.2% | 1.009 | 3.316 | 92.5 | 89.1% | 98.5% |
| 200 | 2,068 | 2.5% | 1.009 | 3.322 | 92.4 | 89.2% | 98.5% |
| 170 | 2,090 | 2.7% | 1.009 | 3.330 | 92.2 | 89.1% | 98.5% |
| 100 | 2,133 | 3.9% | 1.009 | 3.351 | 93.0 | 89.1% | 98.5% |

(The baseline already has `got` pinned to `TKPWOT`. "Comfort" is `ergonomics::weighted_outline` per
word weighted by use, printed by `build --report`.)

**Why 550.** Onset-only keeps the cost small at any rank: 0.02 keys a word and 1.2% comfort at 550.
The binding limit is not the keys-per-word guard (3.272 with 2% slack, 3.337 ceiling; every rank in
the table passes it) but the Gutenberg-prose guard in `quote_corpus` (at most 7.2% of words may
cost more keys than Plover): rank 300 reads 7.3%, 500 and 520 read 7.2% rounded and fail, 550, 600
and 700 pass. Guards were not touched. Left exempt, so left with a dropped onset: *make* `AEUBG`,
*great* `RAET`, *guy* `TKPAOEU`, *give* `EUF`, *gave* `AEUF`, *gone* `OPB`, *day* `AEU`, *never*,
*because*, *love*, *off*, *much*, *mean*, *god*, *maybe*. Pinning *great* to `TKPWRAET` was measured
at ranks 550 and 650 and fails the Gutenberg guard (7.3%), so *great* is not pinned.

**The th pins, measured and rejected.** The th family is four different dropped-sound shapes in
Plover: *then* `THEB`, *than* `THAP` (fragments of `-PB`, `-PL`), *them* `THEP`, *that* `TA` (`T` for
`TH`), beside *this* `TH`, *these* `THEZ`, *those* `THOZ`, *they* `THE`. Pinning `then = THEPB`,
`than = THAPB`, `them = THEPL`, `that = THA` makes the family consistent but costs keys on four very
common words, and the Gutenberg guard fails at every rank: 8.4% at 550, 8.3% at 700, 7.9% with the
check switched off altogether (K = infinity), against 7.2% allowed; the hand-picked 100-passage
guard reads 6.4% against 6.2%. No exemption rank can pay for them, so they are not pinned; *then*,
*than*, *them*, *that* keep Plover's shapes (all exempt). A guard nudge would be needed, and the
user has said no nudges.

**What changes.** 1,946 primaries (1.4% of speech); of the top 1,000 words only 34 change: *got*
`TKPOT` -> `TKPWOT`, *black*, *book*, *white*, *small*, *glad*, *given*, *giving*, *loved*, *report*,
*goodbye*, *general*, *ya*, *class*, *dark*, *blue*, *broke*, *group*, *normal*, *ground*, *gold*,
*bar*, *government*, *detective*, *difficult*, *scene*, *cell*, *girlfriend*, *starting*, *private*,
*neither*, *things* `-FRLGZ` (the whole TH dropped, allowed), *thinks* `THEUS`, *ass*. (`grab`, `green`,
`grow`, `glass`, `judge` `SKWRU`, `plan`, `stop`, `find` are keyed; the Y of *use*, *used*, *using*, *user*,
*unit* before `UW` is a glide, not keyed.)

**Comfort.** Of the top-1,000 words that changed, some got a worse gap or stretch term than before
(*glad* `TKPWHRAD`, *class* `KHRAS`, *small* `SPHAL`); each is a faithful onset that needs its keys
(`TKPW`, `HR`); keeping the old form would be the drop the rule forbids.

**Guards.** None moved: keys-per-word baseline, the ergonomic ceilings and the quote-corpus floors
are as before, and the acceptance-gate list and `site/test.mjs` are untouched.

**The `ar` effect.** `ar` used to keep `AR`; now the phrase pass gives `AR` to *for a* and `ar` is
`A/+R/+*`. Cause, shown in the data: Plover's brief for *czar* is `A*R`, which drops its `Z` and
`STKPW` onset, so it is no longer a candidate; `A*R` is then free for *arr*, one of `ar`'s own
fallbacks is cheap, and the phrase pass (which may take a stroke from a rare word when the
phrase is worth more than the word's loss) takes `AR`. Harmless: *ar* (rank 8,370) is still
reachable, and the test now accepts either holder of `AR` and requires `ar` to have an outline.

**What regresses if undone.** Remove step 5b in `src/generate/candidates.rs` or set
`faithful_exempt_rank` huge: `graph` is `TPWRAF`, `grab` `RAB`, `green` `RAOEPB`
again, about 1,900 words lose their keyed onsets, and the guard test
`no_primary_outline_past_the_exemption_rank_drops_an_edge_consonant` fails.

## Fourteen more theories as a pool of briefs (2026-11-16)

**The request.** "increase the amount of theories uses in parsing to help increase the pool of
sensible briefs. Platinum? Josiah? Palantype? Magnum? MagWing?" The generator drew its gold
briefs from Plover and Lapwing only.

**What exists.** Searched for each name. *Magnum* is sold with its book (the author took the
dictionary down); its derivative, Stan's `stanmain.json` (`stanographer/steno-dictionaries`), is
free. Thirteen court-reporting theories are published as JSON from Stenovations
(`user202729/plover-resources`): Bryan, StarTran, Steno Foundation, The Steno Way, Tri-C,
Pennsylvania Clinic, RealWrite, Robert Walsh Gonzales, San Antonio, South Coast College, StenEd,
Stenograph, Thyra Ellis. *Platinum* has transcripts only, *Josiah* and *MagWing* nothing found,
*Palantype* (`rubenmoor/palantype`) is another layout, not readable here. Di's and Ted's are Plover
theory, nothing new.

**The mechanism.** `fetch` downloads them as `data/dictionaries/theory-*.json`; `Gold::load` merges
every such file into `Gold::extra` (one outline list per word); `enumerate_candidates` holds them
and step 5b keeps only those that take **fewer strokes than every other candidate** the word has.
`lookup_cache` keys on the files and its magic is `2`.

**Two versions measured and rejected first.**
1. *As Plover and Lapwing are treated* (all candidates, the commonest 550 exempt): keys 3.300 to
   2.973, comfort 92.1 to 80.6, one-stroke coverage up everywhere, but `job` became `KWROB`,
   `liquid` `KHREUD`, `dock` `TKAUBG`, `public` `P-B`, `take` `TAE`: the exempt words took any
   theory's shorter variant, dropping sounds from the commonest words, and 13 tests that pin
   outlines failed. The contested count after peeling was 18,802 against a ceiling of 18,000.
2. *Never exempt, faithful onset only* (`faithful_any`): keys 3.067, comfort 85.2, 9 failures:
   the onset check is blind to a stray key (`KHREUD` for `liquid`) and `liquid` still lost
   `KWEULD`, which the solver tests read.

**The rule kept.** An outline from another theory must save a stroke, whatever the word's rank and
faithfulness. Plover and Lapwing keep exactly the behaviour of the faithful-outline entry above.

**A bug the guard found.** `faithful_tests` measures "saves a stroke" against the rules' reading
under *any* pronunciation; step 5b compared with the first one only, so `notices` (a second
pronunciation reads in one stroke) let a one-stroke `TOES` through. 5b now takes the minimum over
all pronunciations.

**Measured** (same data, full builds): strokes per word 1.009 to 1.004, keys 3.300 to 3.284,
comfort 92.1 to 92.5 (worse: more words sit on dense one-stroke briefs), one-stroke words 10k-20k
78.2% to 89.6%, 50k-100k 56.7% to 68.0%, contested after peeling 17,755 (ceiling 18,000).
`solve --eval 125`: backups top-1 89.2% to 89.0%, weighted by use 92.7% to 91.7%; `--taught
10000` 98.5% unchanged. The Gutenberg-prose, quote-corpus, keys-per-word and ergonomics guards
passed untouched (242 tests).

**What changed in the docs.** Fourteen outlines in lessons and Reference pages went stale and were
replaced (*penguin* `PEPB/+WEUPB`, *incorrect* `EUPB/+KREBGT`, *building* `PWHR-G`: now
*assembling*'s, *euro*, *stamp*, *beige*, *argh*, *excuse*, *implications of*). The two phrase
tests that used *accuracy* and *added* as their two-stroke hosts now use *array* and *assess*
(both two strokes with or without the new pool). The exemption-rank table was measured before
this and says so.

**Cost to know.** The solver reads a point less of the speech by use (92.7% to 91.7%), and some
family shapes change hands. If the solver number matters more than the strokes, delete the
`theory-*.json` files and everything returns to the previous build: the pool is data, not code.

**What regresses if undone.** Remove `briefs_extra` in `src/generate/candidates.rs`: the 10k-20k
one-stroke share returns to 78.2%.

**Alternates from the same pool.** Asked whether more dictionaries also mean more outlines
covered. Before: only a stroke-saving outline survived step 5b; everything else the theories wrote
was dropped. Now `fill::extras` also reads `candidates::theory_spares` (one stroke, `faithful_any`,
`matches_real_consonants` under some pronunciation, `typable`) and places them where the stroke is
free, inside the existing three-extras and three-key limits. Measured: extras 24,652 to 25,672
(+1,020); primaries, strokes, keys, comfort, solver and taught numbers unchanged to the digit. The
first version lacked `typable` and `no_generated_stroke_needs_an_impossible_pinky_chord` failed:
the Stenovations theories use chords this layout cannot press. Unused and left out: 22,303
single-stroke outlines for 12,155 words (nearly all words that already have a one-stroke outline),
and 218,653 multi-stroke ones (not sampled; the single-stroke sample had noise such as *action*
`-BGS` and *entity* `SPWEUT`). Raising `MAX_EXTRAS_PER_WORD` or `EXTRA_KEY_MARGIN` would admit more;
not done, because an alternate is one more stroke the solver cannot read as something else.

## Gold-only words join the solver (2026-11-16)

**The request.** "I am looking for alternate defs as much as just a more exhaustive dictionary ...
*strategy* could be moved then *supercalifra* can be put there ... and our non-live solver should
handle this." *supercalifragilisticexpialidocious* had no entry: ranked 115,821 (past the 100,000
cut) and pronounced by no source, while Plover and Lapwing both write it `STPRAPBLG`. A leftover
pass could not give it the stroke; only the solver can move a holder.

**The change.** `ranked_words` appends `Gold::vocabulary` (everything Plover or Lapwing writes, plus
what two or more of the other theories write: 56,608 words with the Plover/Lapwing part alone,
63,244 with the corroborated words) after the core list. A word with sounds takes the normal pool;
one without gets `gold_only`: its one-stroke typable gold outlines, no faithful check (nothing to
check against), nothing repaired. `settle` counts every word at least once said, so a rare word
can take a stroke whose holder has an equal-cost way around. Multi-stroke gold is not borrowed:
other theories' strokes carry no join key. `pron[...]` indexes that assumed every word had sounds
now use `get`.

**Result.** *supercalifragilisticexpialidocious* `STPRAPBLG`; *suffrage* (which the other theories'
pool had put there) `SUFRPBLG`, same cost. Dictionary words 47,620 to 63,244, extras 25,672 to
27,609; strokes 1.004, keys 3.284 to 3.287, comfort 92.5 to 92.7 (the extension words' own
strokes; the core is unchanged); `solve --giant` 85.7% to 85.5%, `--taught` 98.5%, use-weighted
backups 91.7% to 91.8%; unweighted backups 89.0% to 72.7% only because the test set grew from
30,962 to 40,142 with about 9,000 backups of words the solver's lexicon does not contain.
Documented outlines that moved: *swamp*, *clothes*, *lately* (replaced in Reference).

**Counts.** "Unplaced" and "contested" count only the core vocabulary (ranked below `common`, with
a pronunciation), as the guards meant: unplaced 367 of a ceiling of 450. Contested rose from
17,747 to 18,690 (Plover/Lapwing-only words: 18,272), over `CONTESTED_MAX` 18,000, a size bound on
the solver's input, not a quality gate; build time is unchanged at about a minute and a half. The
user approved raising it to 19,500 ("if you think its an upgrade yeah"). Every other guard
passed untouched (241 of 242 tests; the 242nd is that ceiling).

**What regresses if undone.** Remove the `more` list in `ranked_words`: *supercalifragilistic...*
is composed in 14 strokes again.

## Josiah theory joins the pool (2026-11-16)

**The question.** "did we ever get josiah theory added." The first searches found nothing under that
name; a second found the Plover blog post (July 2023) and the repository `Josiah-tan/Josiah_theory`
(`user.json`, 62,271 entries, no licence file). *Platinum* publishes its dictionary only as a
members' download (RTF) on platinumsteno.com, so it is still out.

**What it is.** A write-short, Magnum-flavoured dictionary on a Plover-like core, with an extra `^`
key beside `*`. 11,417 entries use that key; the parser does not know it and drops them, which is
right (no such key on this layout). Of the rest, 26,725 are plain words, 19,758 of them one stroke.
It is the file `theory-josiah.json`, added to `fetch`'s list; nothing else changed in the code.

**Measured** (against the previous build, gold-only words included): dictionary words 63,244 to
64,015, extras 27,609 to 31,928, strokes 1.004 to 1.003, keys 3.287 to 3.285, comfort 92.7 to 92.8,
one-stroke words 10k-20k 92.6% and 50k-100k 68.8%, `solve --taught` 98.5%, `--giant` 85.5%,
use-weighted backups 91.8% to 92.6% (Josiah's briefs read as the solver's own phonetic guesses
more often than the earlier pool's). Contested after peeling 18,690 to 19,101 (the user-approved
ceiling is 19,500: 400 of headroom left, so the next big source needs the ceiling or a smaller
vocabulary). *inconvenience* became one stroke, so the `in-` example in the lessons is *indistinct*.

## Borrowed phrases feed the phrase pass (2026-11-16)

**The question.** "how can I use the new dictionary to potentially take some inspiration from their
briefs ... Josiah is pretty aggressive right", then "build anything you want, and choose what is best".
Measured first (`Josiah` against the built dictionary): 677 words where Josiah is a stroke or two keys
shorter, mostly arbitrary one-stroke forms of words already one stroke (*like* `KWH`, *by* `P`); and
**8,606 one-stroke phrases lyk has no entry for**, among them the commonest pairs said (*to the*, *on
the*, *to be*, *do not*, *with the*, *out of*, *going to*). The phrase pass only merged two words' own
strokes, so a pair whose strokes overlap, or whose merge another word holds, never got one. Words
were not worth building (Josiah's single-word briefs are the stroke-saving ones the pool already
takes); phrases were.

**The change.** `Gold::phrases`: every one-stroke phrase of two plain lowercase words that Plover,
Lapwing and the fifteen theories write (read from the files like the rest, kept in the lookup cache,
magic unchanged because the key includes the files). `enumerate_phrase_candidates` offers for each of
the top 20,000 pairs the merge first and the borrowed outlines after it, cheapest first, deduplicated
fully (a non-adjacent duplicate made the arbitration crown the later copy and skip the merge, which
broke *of the* `-FT`); the pass commits the first whose stroke it can have, once per pair
(`done`). A borrowed outline is dropped when some pair's own merge produces the same stroke, so a
commoner borrowed pair cannot take it from the derivable one (two theories write `ST` for *is the*,
which is said more than *it is*; *it is* stays `ST`). The takeover rules (top 1,000, protected top
5,000, worth more than the word loses) are unchanged.

**Measured.** Phrases 5,207 to 7,373, 89 took a stroke from a rarer word; strokes 1.003, keys 3.282,
comfort 92.78 to 92.56 (better); contested 19,101 (unchanged); use-weighted solver 92.6%, taught
98.5%, giant 85.5% (unchanged). 241 of 242 tests; the 242nd is the contested ceiling still at 18,000.
The two phrase tests that pin *of the* `-FT`, *in the* `TPH-T` and *it is* `ST` pass unchanged.

**The answer to "intuitive".** A merge can be worked out; a borrowed phrase has to be memorized, so the
merge is always tried first and a borrowed outline is only a fallback. The real step toward an
intuitive whole language is the phrasing grammar of lessons 19 and 20 (slots for who, what, how),
which the generator does not build yet; it is the next highest-value build.

**What regresses if undone.** Delete `Gold::phrases` use in `enumerate_phrase_candidates`: the commonest
pairs that cannot merge (*to the*, *on the*) lose their one-stroke phrase.


## First-up exceptions: exempt the held base (2026-11-20)

keymux now reads `{:firstup:except=KEYS}`: lifting an exempt key first sends nothing, so a held base
lifted early cannot send the stroke with the tapped keys still down. Audit of every first-up group:

- **Modifier chords (1,665):** `{:firstup:except=-FRPBLGTS}`. The right hand (`F` `R` `P` `B`
  modifiers, `L` `G` `T` `S` ender) is held; left keys and vowels are tapped. `D` and `Z` are never
  in these chords, and no left-hand key is exempt.
- **Cursor, select, word, Home/End/Page chords (20, `STPH-` and `STPH*`):**
  `{:firstup:except=STPH*}`. Held left-hand base, tapped right-hand direction.
- **Backspace `PW-FP` (1):** plain. Both halves are about equal fingers, no fixed base.
- **Overlay, tape, keyboard, lookup, outline controls (9):** plain. They are a family whose held
  keys change from stroke to stroke (`PHRO*L` to `PHRO*LS`), so no base is clearly separable.
- **`sticky-plus.rs`:** untouched; it uses the plugin `send_early`, not the marker.

Needs the keymux build with `{:firstup:except=...}` installed before `lyk deploy`.

## Glued letters are first-up, `*` exempt (2026-11-20)

The 52 glued fingerspelling letters (`A*` a, `A*P` A, ...) carry `{:firstup:except=*}`: hold `*`,
tap letter chords, one letter per tap; lifting `*` first sends nothing. Written by hand in
`rules/reserved/punctuation.json` (no generator). Nothing else in that file is first-up; no letter
stroke is also a command or modifier stroke, and every letter has a key besides `*`. The site
engine (`site/js/engine.js`) ignores the marker when reading an entry. Cost: a multi-key letter
chord (`TK`, `KW`) now goes on its first key up, so lifting one key early leaves the other for the
next stroke. Needs the keymux build with `{:firstup:except=...}` installed before `lyk deploy`.

## The phrasing grammar is built, and fixed before words settle (2026-11-20)

The 3,758 phrases of `plans/08` are a dictionary role of their own, `02-lyk-phrasing.json`, from
`rules/grammar.toml` (the parts) and `src/phrases/grammar.rs`. Three choices:

- **Fixed first, like the suffixes.** The strokes are claimed in the book after the reserved
  strokes, the suffixes, `I` and the literal `[word]` briefs, and before any word settles, so a
  word whose own candidates land on a starter chord settles on its next outline. Placing them last
  (taking only what is free, or only from rare words) left the commonest *you* phrases out: `KPWR`
  *you do* is *pity*, `KPWRO` *you will* is *embryo*, `KPWRES` *you said* is *impress*, all stems
  of families that keep their primary. Cost: 122 words changed a non-backup outline, of the 5,000
  commonest only *pity* (`P*EUTD`) and *impress* (`EUPL/+PRES`) moved their primary; weighted keys
  per stroke stayed 3.252. All 3,758 are placed; a phrase whose stroke a reserved entry, a suffix
  or a literal brief holds is left out and listed by `build --report`.
- **The codes are derived, not listed.** A verb's code is the keys its final consonants write on
  the right bank, its first consonant if it ends in a vowel, plus its first consonant when a
  commoner verb has the code, plus `-Z` when that is taken too. The star a coda cluster carries
  (*think*, `NG K` is `*PBG`) is left off: the star is *not*. The derivation reproduces the
  prototype's 23 codes; a test pins them and `tools/phrasing_prototype.py` compares all 3,758
  strokes (0 different).
- **The merged-pair pass skips the grammar's texts.** 149 merged phrases wrote one of them
  (*it is* `ST`, *you are* `RU`, *it was* `T-Z`); they are gone, so one text has one phrase stroke.
  Lesson 14 and the cheat sheet now teach *is the*, *and a*, *this is*, *if the* as the merged
  examples. Estimated on the author's tape (aggregate counts only): the grammar's phrases occur
  about 0.55% of typed words, saving about 0.2% of strokes, low because most of the tape is word
  lists and commands, not prose.

Lookup (`lyk lookup`, the interactive lookup, the site) lists a phrase's grammar stroke first with
the part each key group says, and explains a grammar stroke part by part. keymux's own lookup is
unchanged: it answers a phrase word by word and does not match a phrase entry by its text.

**`lyk practice` is adaptive by default (vocab.json).** A uniform draw from a frequency band does not know the typist, and growing a vocabulary 500 words at a time is how words get half-learned. So new words are earned (a free learning slot, recent clean accuracy, at most 2 a test) and come in pool order down the whole long tail; mastered words leave learning and return on a 1/3/7/21/60/180-day schedule so they are not forgotten. The pool merges lyk's frequency list with Monkeytype's English lists, with a rank bonus (0.7x) for words in its four ordered lists, because those are the words a typist meets in the wild; its 25k and 450k lists are unordered (the files say so), so they are tiers after the head in a scrambled order, never ranked by their file order. The learning cap is hard (10): a lapse with a full pool stays a level-1 review, and the words entering in a test hold their places before any lapse takes one. Mastery needs 9 of the last 10 clean over 3 days; raise `--learning-cap`, `--count` or the number of tests a day to go faster. Retuned for a typist whose corrections precede the commit: see the next entry. Undoing the earned-word gate or the cap brings back the half-learned words this was made to stop.

**Adaptive scoring counts stumbles, and is tuned to the typist's own baseline.** A steno `*` arrives
as backspaces before the space, so a word the typist stumbled on still commits right and scored a clean
hit: words looked mastered, new words came too fast and the hard ones were not drilled. An attempt is now
clean only if the word committed right with no correction while it was open (a run of backspaces is one
stumble; backspacing over the space reopens, and counts against, the previous word); a stumbled word is a
miss in the vocabulary, a stumbled or wrong word comes back 3 words later in the same test (3 times at
most), and the learning words that stumbled in the last 2 tests are drilled first in the next (twice
each, 3 times after two or more stumbles, ahead of the rest by weight). Baseline (aggregates of one
typist's tape, 39 days): about 31% of word attempts are undone, a typical word with 20 or more attempts is
undone 36% of the time (quartiles 25% and 50%), and the key-press accuracy of 15 practice runs was 66 to
88% with about no committed errors. So a 92% gate and 10 clean in a row were unreachable. Constants: learning
cap 15 to 10, new words per test 3 to 2, the gate 92% to 75% clean over the last 50 (a little above the
typist's average and reachable on a good streak: in the simulated learner at 70 to 75% clean, 80% stalled
new words for days, 70% kept the pool full), mastery 9 of 10 clean, still over 3 days and within 1.5 times
the median speed. `lyk vocab gate N` lowers the gate (kept in `vocab.json`) and `lyk vocab` says why when
no new word has come in for 14 days. Seeding uses the typist's own median error share (not a fixed 5%):
words with 20 or more attempts at or below it start in review (level 1, 2 under 20% wrong, 3 among the 200
most typed), the 10 worst above it in learning; before, a 31%-undo tape seeded 3 review words. Simulated
(90 days, a learner clean 72 to 76% of the time with forgetting, typed through the real session):
about 0.8 new words a day, 3 to 8 learning at a time, vocabulary 73 words after 90 days.

**Adaptive tests have a fixed length and a composition, the gate reads an easy base, stuck words leave
the cap, and the first reviews are spread.** Observed on the typist's real state after 11 tests: tests of
52 to 70 words for a count of 25 (10 learning words placed 2 to 3 times each, every stumble re-queued up to
3 more times, so the test was nearly all the same 10 words and its speed was not comparable with other
tests); a gate of 75% clean over the last 50 attempts at 12% because those attempts were the drilled
words, so no new word could ever be earned; 218 of 303 seeded reviews due on the same day; learning words
that are very frequent words with 0 to 3 of the last 10 clean after about 300 attempts (an outline that
does not suit the hands, not a lack of practice). Changes. (1) A test has exactly `--count` words: a
re-queued word replaces a later easy-base word (never a due review or a learning word) instead of
lengthening the feed, at most 2 copies of a word, 3 after two unclean ones; with no base word ahead it does
not return. (2) Composition of 25: learning words (stuck, new and stumbled-lately included) at most 40%
(10), in priority stuck (2 at most), new (2 words, 2 copies), stumbled in the last 2 tests, others by
weight, once each, with a second copy for the 3 worst if room; due reviews at most 30% (7), longest overdue
first; the rest an easy base of review words not yet due, drawn from the cleanest. (3) The gate reads the
clean share of the first attempts of review words over the last 50 such attempts, or the last 3 tests'
together, not all attempts; it is 70%, not 75%: the tape's review words are clean 74% at the median (25th
percentile 68%, 10th 65%, 303 words with 20 or more attempts), so 75% was a coin flip on an ordinary test, and
the base is chosen cleanest so 70% is reached by a normal day. (4) A learning word with 30 or more practice
attempts since it entered learning, under 30% clean and 7 or more practised days (for a seeded word the
tape's days count, since its attempts before practice were already counted as seeded) is stuck: out of the
cap (a new word can come in), drilled at most twice a test between two of them, unstuck at mastery or 9 of 10 clean with room.
`lyk vocab stuck` shows its outline, key count, ergonomic cost and the usual wrong word from the tape, for the
theory-level question of whether the outline suits the hands. (5) Seeded reviews get due days spread by a hash of the
word over a window by level (1: 1 to 14 days, 2: 3 to 21, 3: 7 to 30, at most 15 a day); an existing
`vocab.json` is not re-seeded; `vocab spread` re-spreads untouched reviews (backup first, idempotent).
Simulated (90 days, one 25-word test a day, seeded with 120 reviews at 90% clean and 10 hard learning words at
about 70%): 130 to 164 words, 33 new words, 10 learning at a time, never more than 7 due reviews in a test.
That is about 0.4 new words a day, slower than the 0.8 of the earlier entry because one copy a test needs
about 10 tests to fill a word's window of 10: more tests a day, not longer tests, is the way to go faster.
A learner clean 5% of the time on every learning word still earned new words (stuck by day 15, 4 or more new
words in 60 days) where the old gate stayed shut. What regresses if undone: a test grows and
becomes the same words, or no word can be earned while the learning words are drilled.

**One practice-word predicate (`practice::words`); `vocab clean`.** The vocabulary had words nobody
chose: `tash` (a one-stroke outline held by a rare word, typed 78 times), suffix and fragment tokens
typed through suffix strokes (`er`, `ed`, `ing`, `kon`, `le`, `st`, `ta`, `ent`), and 428 of 2,528 `new`
words in neither Monkeytype's 25k nor lyk's top 10,000, 305 of them 3 letters or fewer (`ab`, `ack`,
`ahn`). Causes: the tape seed took any dictionary word the tape produced, and the pool accepted any plain
word of lyk's counts or Monkeytype's lists, including the 450k dictionary. Now one predicate serves the
pool, the seeding, the adaptive feed and `lyk vocab clean`: letters (contractions from a fixed list),
two letters or more except `a` and `I`; a word of Monkeytype's lists up to the 25k, or of a short list of
spoken words those lists leave out (`ok`, profanity, `till`), or within lyk rank 20,000 and in the 450k
dictionary (read as written lowercase, so `Sam` is not `sam`) with four letters or more (three within rank 5,000); not a morpheme
fragment (suffix and prefix texts of the rules plus a fixed list, unless also a Monkeytype word up to the
10k: `age`, `less`, `over`); not noise (`prose::noise_letters`); not a Plover or Lapwing capitalised-only
name. `--deep` lifts only the frequency limits. Seeding also skips tape words typed by a `+`
continuation stroke. Why a list of spoken words: a rank band without the dictionary check admitted names
(`jack`, `frank`, `tom`) and subtitle noise (`sighs`, `goin`); `ok` and `shit` are in neither Monkeytype
list nor its 450k dictionary but are words the typist says. `vocab clean` removes non-practice words from
every status into `hidden` (never seeded or introduced again), writes `vocab.json.bak`, and is
idempotent; `practice` runs it once for a file whose `filter_version` is lower than the current one. What
regresses if undone: junk words in review and new, and the practice pool shaped by what the steno
dictionary happens to give a one-stroke outline.

## Question forms: the number bar on the grammar strokes (2026-11-23)

The grammar had no questions (*can you*, *is it*, *do you think*), the commonest structure in the
author's own messages to Claude (aggregate counts, 4,546 prose messages, 146k words: *can you* is in
9% of them; 94 question phrases would save about 1,000 strokes, 0.63%, of 160k). Every one cost two
strokes. Choices:

- **`#` on the statement's stroke, words in question order.** `KPWRA` *you can* → `#KPWRA` *can
  you*; 3,738 questions (3,758 statements; the 20 below are kept as they are). The bar is on none of
  the 3,758 statement strokes and none of the 3,758 `#` strokes is held by any entry, so a question
  takes nothing from anything; the keys are the ones the typist already presses plus one.
- **Why not a merged pair or a new key.** Of 28 two-word gaps tested (*can you*, *can i*, *do i*,
  *did you*, *is it*, *but i*, *okay so*...), most share a key between their two words or the merged
  stroke is held by a word (*curve* `KU`, *key* `KEU`, a backup *sit* `ST`); *can you* is also 1,506th
  by bigram count, outside the 1,000 that may take a held stroke. Every plain key of the grammar is
  taken (vowels, star, `E`, the verb codes); the next best, `S` and `H` on the left, are 98-99% free
  but are starter keys, so a starter chord would read two ways.
- **Placed last, never changing an entry.** `place_questions` runs after the merged pairs and every
  word. A question whose text is already an entry keeps it: 20 merged pairs (*do you* `UD`, *are you*
  `R*U`, *can we* `KWAOE`, *is there* `STHR*`...). They are the exceptions to the rule; moving them
  onto `#` strokes is a decision about strokes the typist may know, so it waits for him. The
  built dictionary differs from the one before only by the 3,738 added lines (0 changed, 0 removed).
- **Do-support for the verb alone.** *have* alone is *do you have* (29 messages, against *have you*
  15); *have been* keeps *have you been*. A spelt-out *not* goes after the starter (*shall I not*).
- **Cost: not a convention.** The other six dictionaries in `data/dictionaries` use `#` with letter
  keys only for 7-97 one-off briefs, never as a flag; stock Plover reads `#` with number-capable keys
  as digits, so these strokes are lyk/keymux's. keymux types digits only for `#` plus number keys
  alone and lets an entry win first (`src/steno/numbers.rs`); every starter chord has `K`, `W` or `R`,
  so no question stroke is a number stroke.
- **Savings are small on prose that is not speech.** Question entries save 1,014 strokes over 712,328
  words of novels (0.17%), none on the 3,105-word quote set, 11 of 5,915 strokes on the extracted
  passages; the 4,886 became 4,875.
- **Rejected, measured:** a connector prefix (*but I*, *so I*, *if you can*; about 0.9% on the
  author's messages) needs about six more marker keys and there is no free one; connector + *I* pairs
  that share `U` (*but i*, *i just*) cannot merge at all. Wh-questions are two strokes (the wh-word,
  then the question stroke). The independent port in `tools/phrasing_prototype.py` checks all 7,496
  strokes (0 different).

## Questions need a number bar a finger can reach (2026-11-30)

The `#` question flag (2026-11-23) was placed on every statement stroke, 3,738 of them, with no
check that the bar could be pressed. On a QWERTY steno board `#` is the number row, two rows above
the home row, pressed by a finger the stroke leaves idle. The ergonomics module had no number-bar
term, so it scored `#KPWRA` and `KPWRA` the same. Measured over the 3,738 strokes: 1,463 have an
idle index finger, 1,197 an idle middle finger, 550 only a ring, 429 only a pinky, 99 no free finger.

- **A question is placed only if an index or middle finger is free** (`ergonomics::number_bar_finger`,
  `grammar::comfortable`): 2,660 of the 3,738 (6,418 grammar strokes in all). The ring finger is out
  because it has the least independence, and a number key pressed with it while its neighbours hold
  keys is the awkward case; the pinky is the far corner. The cutoff is one function: loosening it to
  allow the ring brings 550 back, among them *isn't it* and *have you been*.
- **It costs almost nothing in use.** Of the author's own question use (1,403 occurrences over 4,546
  messages, aggregate counts), 95% land on a stroke with a free index finger and all but one use on
  index or middle; *can you* `#KPWRA` has the whole right hand free. The left-out ones are the
  rare tail (negatives of *it/she/he*, *have been*, verbs with a long right bank).
- **The left-out questions are the two words**, as before this entry; nothing already known moved.
  Merged pairs keep their entries as before.
- The ergonomics module, the Python prototype (`bar_comfortable`) and the site composer
  (`barComfortable`) each hold the rule and are checked against each other: the prototype and the
  generator agree on all 6,418 strokes, the site check proves every question entry passes the rule.
- Not changed: the scorer's total for a stroke still ignores `#`; the bar is judged by whether a
  finger can reach it, not priced. Any new phrase that carries `#` should be checked the same way.

## The number bar is Q; only a split right index leaves a question out (2026-12-07)

The number row was still hard to hit in use, and the finger rule of 2026-11-30 let through strokes
awkward for another reason (`#KPWRA*F`, *can't you have*: the right middle was free, but the right
index held `*` and `F`). The author never presses `S-` with `Q`, so:

- **`#` is `Q`** (`"#|Q": Key(KC_Q)` in the layer's `layout_overrides`; `S-` is `A`; the number row
  still works). The board on the site draws `#` over `S-` and its practice input reads `Q` as `#`.
- **The finger-for-`#` rule is gone** (`number_bar_finger`, `BarFinger`): one row up under the left
  pinky is reachable on every stroke, a column double with `A` on the `S-` starters.
- **Left out instead: `*` with `F` or `R`** (`ergonomics::right_index_split`), two keys side by side
  under the right index with the bar down too. 3,342 questions placed (682 more than before,
  *isn't it* and *have you been* among them), 396 left out, 7,100 grammar strokes.
- The statements keep their `*F`/`*R` strokes: they are the grammar's core and were not asked to move.

## Native engine command names; `{:back}` on `PW*FP` (2026-11-22)

keymux now spells its engine commands natively, so `commands.json` writes `PHRO*F` as
`{:engine:suspend}` and `PHROLG` as `{:engine:toggle}`; lyk's dictionary syntax no longer uses the
`{PLOVER:...}` spelling. The two legacy commands keymux has no counterpart for (`ADD_TRANSLATION` on
`TKUPT`, `RESUME` on `PHRO*PB`) are removed, which freed both strokes (the generator may now give
`PHRO*PB` to a word: *maron* took it and *micron* moved to `PHROPB`). `{:back}` (erase, and `*` types
it again) sits on `PW*FP`: the star version of the Backspace key `PW-FP`, in the undo family's star
column, free of every word, name and other theory's brief that starts a longer outline. Rejected:
`PW*BG` (*barbecue*'s one stroke), `PWA*BG` (*bak*, and the first stroke of over 100 outlines),
`PW*PB` (*button*, 52 outlines start with it). Not added: `{:undo:N}` and `{:redo:N}` (a held `*` and
`R*EUD` repeat), `{:tape:show/hide}` and `{:keyboard:show/hide}` (toggle covers them), `{:barrier}`
and `{:nobarrier}` (markers inside an entry, not strokes).

## Practice: fixed feed, mastery without a day count

Two changes from the typist's and a friend's use of `lyk practice`. (1) The feed is fixed when the test
starts: it no longer regenerates under the typist's hands (a stumbled or wrong word used to replace a
later base word mid-test). `--requeue` keeps the old behaviour; the next-test drill of recently
stumbled words is unchanged. (2) Mastery is 9 of the last 10 attempts clean and a speed within 1.5 times
the median; the condition of 3 distinct practice days is gone (speed and accuracy over 10 attempts
already measure it, and it made a word wait days after it was typed well). `stuck_days` (7 days
practised) stays: it only decides when a word is called stuck. Every attempt counts toward the window,
including the second copy of a word in the same test, so a new word (2 copies in its first test) can be
mastered in about 5 tests and a one-copy word in 10. Simulated (90 days, one 25-word test a day, the
same learner and seed as the entries above, five bad days): 130 words grow to 156 with the fixed feed (26
new words) and to 163 with `--requeue` (33 new; 164 before, with the day rule): the day rule cost almost
nothing in the simulation, because its learner's clean rate is the limit, not the calendar; the fixed
feed has fewer attempts per word (no copies put back), so it grows a little slower. What regresses if
undone: a word that is typed clean 9 of 10 times still waits for the calendar.

## Practice: levels from the pool's lists, and a goal

The typist wanted to see which word set practice draws from and how far to the next ('we're in lv1
monkeytype250 and I want to do all of monkeytype 1k'). The pool was already ordered by frequency rank
(a Monkeytype word's rank times 0.7), which is least to most frequent with Monkeytype's words met
earlier, so the order was not changed. Levels are a *view*: the pool's practice words cut by the list a
word first appears in (`english`, `1k`, `5k`, `10k`, `25k`, lyk's top 20,000, `deep` with `--deep`),
a tier complete at 90% known (review or retired; learning 0; hidden left out), the level the first
incomplete tier. Tiers hold the words a list adds, so `monkeytype 1k` is about 808 words and the 1k
goal's bar (cumulative, 1,008 words) is a separate thing from the tier's. A goal is a tier key or
`words:N` in `vocab.json` (`serde(default)`, not written when unset, so older files load unchanged and
older readers ignore it). Because new words come in rank order rather than tier by tier, a rare word of
a lower tier can come after a frequent word of the next one: the bars follow the vocabulary, not a
fixed course. What regresses if undone: no way to see progress toward a word set.

## Practice: a monkeytype-style results screen

The results screen was a list (ten slowest words, every missed and stumbled word) that said little
about what the test changed. It is now one screen after monkeytype's: big `wpm` and `acc`, a chart of
speed per second, a row of small stats, and panels for stumbled (red), mastered (green), new, stuck
and the learning set with how clean each word is (`word 7/10`), then the level and goal bars. The
engine keeps one counter triple per second (typed, correct, errors), nothing per key; the chart's speed
is the correct characters over a trailing 3 seconds, the raw line one second alone (a steno word arrives
as one burst, so a second alone is spiky). Characters are counted as monkeytype counts them
(`correct/incorrect/extra/missed`), `correct` being the letters and spaces of right words only. What
changed in the vocabulary is computed by comparing the vocabulary before and after the test, so the
panels cannot disagree with `vocab.json`. The slowest-words list is gone (a word's time is not what
stumbles show), `--outlines` now annotates the stumbled words. A smaller terminal loses the chart
first, then the lowest panels, so 80x24 still shows the numbers, mastered and stumbled; the text
version printed after quitting has the same content without the chart. What regresses if undone: the
typist cannot see which words are close to mastery or how far the level bar is.

## Deploy: only to what is installed, and a dictionary export for typeladder

`lyk deploy` assumed keymux and wrote `~/.config/keymux` regardless. `lyk practice` is moving out into
its own program, typeladder, which needs lyk's words and outlines but no engine. So `deploy` now
builds, then hands the result to each *detected* target: keymux (`keymux` on `PATH` or `pacman -Q
keymux`; absent means one `keymux: not installed, skipped` line, exit 0, nothing created) and
typeladder (`typeladder` on `PATH`, `pacman -Q typeladder`, or its config folder existing).
`--only` forces one target (installed or not), `--no-keymux`/`--no-typeladder` leave one out. Every
keymux safeguard (staging, validation, previous files, rollback) is unchanged. typeladder gets one
file, `<config>/dictionaries/lyk.codes.json`: a flat `{"text": "OUTLINE"}` object, sorted, one entry
per plain word or phrase, the outline being what `lyk lookup` lists first (`cheapest_deployed`, so a
backup stands for a word only when the word has no other entry). Written by temp file and rename, the
file it replaces kept as `.previous` (not when the content is identical, so a repeat deploy cannot
erase the real previous), and `--rollback` restores it too. `config.toml` and every other file there
belong to typeladder and are never touched. Chosen over exporting a separate `lyk export` command
because the user already runs `deploy` after every rule change, so the export cannot go stale. What
regresses if undone: a machine without keymux cannot run `deploy` cleanly, and typeladder has no
dictionary to read.

## Practice moved out: typeladder

`lyk practice` and `lyk vocab` (the adaptive typing test, its vocabulary, tiers and results
screen) moved to their own package, typeladder (`~/code/noahlyk/typeladder`), made generic: any
steno theory, text expander or plain typing, with the theory's outlines read from a dictionaries
folder as optional hints. Why: the test is not steno theory; a friend on a text expander wanted
the same tool, and the adaptive part is what matters, not the engine. lyk keeps only the side that
is lyk's: `lyk deploy` writes `lyk.codes.json` for it. Removed with it: the practice-only tape
helpers in `mistakes.rs` (`word_stats`, `wrong_words`), the state-folder paths, the Monkeytype
frequency lists in `fetch` (the 450k list stays, for `verify --giant`) and the `ratatui`
dependency. `lyk practice` and `lyk vocab` stay as hidden commands that print the pointer, so old
muscle memory gets directions instead of "unknown command". What regresses if undone: two copies
of the same test to keep in step.

## Wrapping a word in a pair of marks: the number bar on the pair's strokes

Six pairs (backtick, double and single quotes, parentheses, square and curly brackets) gained two
strokes each: `#` + the open stroke wraps the next word (`{:surround:next:OPEN:CLOSE}`), `#` + the
close stroke wraps the word just typed (`{:surround:last:OPEN:CLOSE}`); and `{` got its missing
opening stroke, `TPR-BGT`, the mirror of `[` `PWR-BGT` / `PWR*BGT` beside its existing `}`
`TPR*BGT`. Why the number bar and not a right-hand key: the pairs' strokes share no free key that
every one of them can take. `-D` collides with words on `A*E`/`AE` (single quote), `PREPB`,
`PR*EPB` and `PWR-BGT`; `-Z` on `AE`, `A*E`, `KR-GS` and `PREPB`; `-F` on `AE`, `A*E`, `KW-GS`,
`KR-GS`, `PREPB` and `TR-RL` (checked against `rules/`, a fresh build and the deployed files). `#`
is free on all twelve (lyk uses it only for the name lane's lone `#` and the phrasing grammar's
questions), so one rule covers every pair with no exception, and it repeats a rule the typist
already knows: the number bar turns a stroke into a variant of itself (a statement into its
question). The wrapping itself is a generic keymux meta (`{:surround}`); lyk only maps strokes to
it. What regresses if undone: wrapping a word takes three strokes (open, word, close) and wrapping
one already typed needs undo and retype.

## Memorized outlines: the typist's own strokes outrank every brief

`rules/memorized.toml` lists, per word, the outlines the person typing has drilled into muscle
memory (802 words, 877 outlines at first, mined from the steno tape plus five named by hand:
*than* `ÞAN`, *then* `ÞEN`, *lie* `LĪ`, *child* `ČĪLD`, *consider* `KHR`). They are fixed before
every brief and every settled word, and nothing can take them. `rules/briefs.toml`'s literal
entries are renamed *set briefs* (the theory's choice, still revisable); the word "pinned" no
longer names them. Why a separate list rather than more set briefs: the two differ in who owns
them (the typist vs the theory) and in what happens to the word's other outlines. A memorized
word keeps competing for other strokes, but at its frequency weight divided by 1,000,000, so its
other outlines are typo protection that any word with a real use outbids (*than*'s `THAP` goes to
the phrase *that that*). This is a weight, not a ban: with no other bidder the word keeps the
stroke. The spare is filed as an extra (never a second primary), reserves nothing, takes none of
the strokes rarer words give up, and a phrase may take it at any rank without rehoming it. Found
while building it: `settle::problem` weighted words by `setup.count`, ignoring `Pools::weights`,
and the phrase and family primary maps kept the *last* primary-type entry per word; both now take
the memorized outline. Measured against a fresh `main` build: of the outlines kept on the tape in
the last five days, 31 change meaning, 3 by request (*child* `ĪLD`, *like* `LĪ`, *lie* `LĪ*`) and
the rest kept once each. Frequency-weighted keys per stroke went from 3.25 to 3.28. What regresses if undone: the generator may again move or reassign
strokes the typist uses daily whenever a cost or frequency changes elsewhere. Cost of it: the
Gutenberg quote benchmark's share of words costing more keys than Plover's rose from at most 7.2%
to 7.9%, the memorized outlines being longer than the cheapest on purpose; its bar is now 8.0%.

## The rules files are written in short notation, read with the base aliases

`rules/memorized.toml`, the set briefs of `rules/briefs.toml` and `rules/names.toml` were raw keys
because their reader (`stroke::parse_outline`) read short notation only through the table a build
writes (`out/lyk/.keymux-notation.json`), absent before the first build. They are now read by
`notation::parse_rules_outline`: raw text stays raw, anything else is read with the base aliases of
`rules/plover.toml`, the fixed `CLUSTERS` and the vowel marks, never the measured compounds
(`ST` = `-FT`, `SK` = `-FBG`), which a later build may measure differently and which, unlike the base
letters, do not spell the same keys letter by letter. 574 memorized outlines and 19 set briefs moved
to short notation (the typist's own spellings for the ones named by hand, else the dictionary key's
spelling); 12 memorized words that only a measured compound shortens stay raw. Checked by building
before and after: every dictionary file byte-identical. What regresses if undone: the files the
typist edits by hand go back to raw keys he does not think in.

## One memorized outline per word, every rules outline in alias letters

A memorized outline is a stroke no other word can ever have, so the list keeps exactly one per
word (806 words): the typist's named pick, else the one used most in the last five days; his
others (*where* `*R`, *keep* `KĒP`, *form* `HORPL`) are spares the solver may give away. Hand
picks in the same pass: *we're* `W-R`, *keep* `KP`, *begin* `GIN` (be- dropped, taken from *gyn*),
*friend* `FREN`; *tash* removed (a drill misstroke the mining kept). Every outline in
`rules/memorized.toml` and the set briefs is spelled with the base aliases wherever they apply
(*fast* `FAFT`: F for `TP`, the measured `ST` cluster left as its keys), the split that best matches
the word's spelling chosen where several read the same keys; `Ʊ` and a real `X` are kept as written.
Checked by building before and after the respelling: every memorized and set-brief outline types the
same keys (only *friend* changed, by hand). Cost of one per word: the quote benchmarks' share of words
costing more keys than Plover's went 6.2% -> 7.1% (hand-picked) and 7.9% -> 8.3% (Gutenberg); bars
7.2% and 8.4%. *has*'s set brief `HA` is dropped (memorized `HAZ`).

## Families: the "-s" ending is `-Z`, regular members hold their shape

The typist's complaints: *feels* had `FĒLS` while `FĒLZ` typed *feelings*, and *thinks* was its
own `THEUZ` though *think* is `-Ŋ`. His rule, now the theory's: **`-Z` is the added *-s* ending,
whatever it sounds like; `-S` is a word's own final *s* sound** (*race*, *always*). Before, the
ending took the key of its sound (`+-S` after a voiceless sound), and every word spelled with a
final *s* also got a `-S` copy of its `-Z` coda. Changes: (1) the *-s* family link and its backup
are always `+-Z` (irregular plurals too); (2) a word whose final *s* is its *-s* ending gets no `-S`
copy (`Origin::Voicing`); (3) `unstrand` compared raw costs, so after settling it moved a family
member off its discounted shape onto any lighter free candidate of its own (*drugs* to Plover's
`TKRUGS`, *building* to `PW-LG`): a regular member's shape now counts at the family discount there
too; irregular forms still move (*held* stays `HELD`); (4) the faithful-onset rule stripped every
family shape that dropped an onset past rank 550, so a brief root's regular members never got its
shape: it now applies only to irregular forms and prefixed words (*thinks* `-ŊZ`, *gives* `EUFZ`);
(5) `release` treats a memorized word as rare (its weight is divided), so a memorized word could
give its family shape up to a commoner word's extra: it no longer does. After a final `-T` the
shape `-TZ` cannot be struck (a diagonal), so those members (290 of 1,534 in the top 10,000:
*cats*, *hearts*) keep their own `-TS` reading; their backup is `+-Z`. `+-S` still types *-s* as a
standalone stroke, so old habits work; the docs teach `+-Z`. By hand, at the typist's request:
*feels* is memorized `FĒLZ` (was the tape-mined `FĒLS`, which he called backwards); `FĒLS` is now
an extra of *feelings*. Tried and rejected: the ending by its sound (`-S` voiceless, `-Z` voiced),
measured first; it changed fewer of his outlines (52 against 71) but is not his rule. A four-key
family discount: more members on their shape, more of his outlines changed (*finger* among them).
Measured on a fresh build against `main`: members on their exact family shape 2,042 to 2,432 of
3,505 in the top 10,000 (611 onto it, 221 off: 193 of those are `-T` roots, whose `-TS` was the shape
under the old rule and whose `-TZ` cannot be struck); "follows the family" (`family --report`) 2,591 to 2,849; 7,010 words changed
primary; 71 outlines kept on the tape in the last five days changed meaning (171 kept strokes of
59,279). `02-lyk-memorized.json` changes only *feels*. Cost: frequency-weighted keys per stroke
3.285 to 3.289 (`score`, top 20,000); the ergonomic average of ranks 1,000-10,000 248.3 to 260.0
and past 10,000 314.2 to 321.3, ceilings 250 and 320 raised to 265 and 325; words costing more keys
than Plover's in the quote benchmarks 7.1% to 7.4% (bar 7.2 to 7.5) and 8.3% to 8.42% (Gutenberg,
bar 8.4 to 8.5); the acceptance gate's *gasps* is now `TKPWAFPZ`. The larger dictionary shift also
moved two every-`n`th samples of the solver contract tests onto known cases (the solver lowercases
*I'd*; `#` then `R*EUFR` is the name *River*), the same on `main`: the entry sample leaves out
capitalized entries (the full run still counts them) and a fixed point that begins a longer entry is
not tried between runs. What regresses if undone: a family's *-s* member drifts back to a respelled
or lighter outline unrelated to its root, and a brief root's members go their own way.

## Every outline written with the aliases, the table's reading where the split is not known

The short notation wrote a group of keys as its symbol only where the split was known; every other
outline (a brief, a phrasing stroke, the name lane, a solver read keymux had no report for, a
misstroke) was raw, a key each, on the grounds that a guess at its split could be wrong. The typist:
"lyk has aliases, that's the theme", and "extreme coverage of our dictionary with our key aliases".
Now every outline is written with them: its known split first, else **the table's reading of its
keys** (`TPHAEPL` *enemy* is `NAEM`, `+TKU` is `+DU`), else the shortest other grouping of the
aliases that reads back (where the table's reading would read back as other keys; none in the
current build), raw only where nothing reads back. This is a reading of the keys, not a claim about
the sounds. Two things keep it exact: a known split that is a key each where the table would group
the keys (`ORB` *orb*, not `OŠ`) is listed in the notation file's `outlines`, since a raw key cannot
say so; and keymux got a generic `"unknown": "table"` option so a stroke no key spells (a misstroke,
a solver read with no report) is written by the table too instead of a key each. The solver's
`groups` report now says nothing for a run with a stroke it took whole whose keys a table could
group (`TKPWR-P` read as *group*): it used to report no groups for it, which keymux wrote raw.
Checked by building before and after: 0 of 5,298,517 entries changed meaning (every key read back
to raw); shipped keys with an alias 40% to 93% (106,730 to 246,877 of 264,743). What regresses if
undone: briefs, phrasing strokes, names and solver reads go back to raw keys.

## `SP-LS` takes out the space on screen, not between two entries

`SP-LS` was Plover's `{*!}`, which joins the last two translations: after two fingerspelled
letters (already glued) it changed nothing, and it could not be struck twice. It is now keymux's
generic `{:retro_join}`: the nearest space behind the cursor, repeatable. Because it rewrites
text that may have been typed by hand, keymux limits it to what it can still rely on (no new
line, key press, click, held key, or more than 100 characters). What regresses if undone:
`proton` then fingerspelled `db` cannot be joined.

## The vowel key `ə` (2026-12-11)

**What changed.** A new key, `ə` (physical `Z`, the left pinky's bottom row; typed `'` too), means
"this word starts with a vowel": the stroke writes `ə` plus the plain outline of the rest (*away*
`əWĀ`, *attack* `əTAK`, *other* `əÞER`, *add* `ə-D`). Additive: no outline is removed and the key is
never required. Where the word starts with a weak (unstressed) vowel, its rest is written as a word of
its own would be, and its own outline was a `*` dodge (*attack* `TA*K`, the star only there to tell it
from *tack*), the `ə` outline becomes its own (`Origin::Weak`, file `02-lyk-weak.json`, ranked right
after a memorized outline) and the dodge stays; every other vowel-first word gets its `ə` outline as
another way in (`Origin::WeakAlternate`, in `02-lyk-alternates.json`). A memorized outline or a set
brief never gives way. Collisions are settled in a fixed order (promoted words first, then frequency)
and counted by `build`. Rules in `src/rules/brevity.rs` (`weak_lead`), placement in
`src/generate/weak.rs`; the solver reads `ə` as one unwritten vowel, any.

**Rest that starts no syllable.** *accept* (`K S`), *expect* (`K S P`), *enter* (`N T`), *already*
(`L R`): the consonants are pressed together anyway, each one's keys in steno order, a key already down
adding nothing, at most two out of order (the lattice's `shared_groups`): *expect* `əSKPEKT`, *enter*
`əNER`. A rest with no vowel is the right hand (`ə-D`). These are alternatives only. Only the classic
outlines' splits (weak first vowel, a rest written as a word) are recorded for the short notation:
recording the others changed its symbols (`TKPH` became `NK` from *under*, `-FRPBZ` `NČZ`), rewriting
hundreds of unrelated words' keys.

**Why.** The `*` dodges on weak-vowel words (`TA*K`, `WA*E`, `HRO*EPB`) are arbitrary to learn: the
star says nothing about the word. `ə` says exactly what was left out, so the outline is predictable
from the sound; and for any vowel-first word whose outline drops or reorders its first vowel (*expect*
`XEKT`, *enter* `*EPT`), `ə` + the rest is a way in that follows from the sound alone.

**Mark.** Shown `ə` everywhere (it reads as "a vowel"); `'` is accepted as a way to type it by lyk,
the site and the tools. keymux reads extra keys by their one character, so its add window takes `ə`
only: a typed alias for an extra key would need a generic keymux change (the notation file's `ascii`
covers hand and vowel tokens only). Written after `+`, `~` and `#`; keymux writes its extra keys before
`#`, and every reader here takes either order.

**Bits.** lyk's own bit is 25 (`Stroke::WEAK`; `+` 23, `~` 24). In keymux it is the second extra key,
bit 24 (`extra_keys: ['+', 'ə']`): `+` must stay first, since the plugins read it as bit 23. The run
reaches the solver as text, so the two layouts never meet.

**Rejected.** A `ə` outline from a word's second pronunciation becoming its own outline (`replace`
has an `ER0 P L EY1 S` variant): only the first pronunciation promotes. A stressed first vowel, a
pressed-together rest or a vowelless rest becoming a word's own outline: only alternatives. A star to
tell two `ə` outlines apart (*accept*, *except*): that is the dodge the key exists to remove; the
commoner word keeps it.

**What regresses if undone.** The `02-lyk-weak.json` file, the keymux config lines and the site's
board key all have to go together; without the key, the promoted words fall back to their dodges.

## The generator rewards `ə` outlines (`rules/vowel-key.toml`)

**Rule.** A vowel-first word whose `ə` outline (first pronunciation) costs strictly less than its own
outline, less `reward`, takes it as its outline; the old one stays as another way in. Cost is strokes
(25,000) and keys (1,000, the `ə` key one of them), no ergonomic term. A memorized outline or a set brief
is never displaced. A rewarded outline is its word's own only for the commonest word that wants the text.
`reward = 0` (strictly cheaper).

**Measured** (build before/after; main outlines switched to `ə`; top 5,000 words by frequency):

| `reward` | words with `ə` as own | switched | switched in top 5,000 | top-5,000 dodges | entries lost |
|---|---|---|---|---|---|
| none (before) | 662 | 0 | 0 | 744 | 0 |
| 0 (shipped) | 2,836 | 2,186 | 47 | 734 | 13 |
| 1000 | 3,421 | 2,775 | 80 | 730 | 18 |
| 2000 | 4,858 | 4,218 | 152 | 721 | 25 |

The switched words (all ranks) went from 5,001 strokes and 157 dodges to 3,150 and 28 at `0`.
**Why `0`.** Above it, the top-100 drilled outlines start to move (`us` `US` to `ə-S`, `our` `OUR` to `əUR`
at 1000) for one key saved at best; at 2000 a key more is accepted. At `0` the first word displaced is rank 470.
The 662 dodges stay. Entries lost are `ə` outlines that another word now holds; no word lost its last outline.

**Does not move.** Short, stressed or brief-pinned words: *other*, *enter*, *expect*, *about*, *over*,
*again*, *open*, *else*, *after*, *against*, *each*, *only* keep their outlines (their `ə` outlines cost
more keys). *area* stays `YA*ER` (one stroke) against `əRĒ/+A` (two): one stroke fewer outranks a
dodge at any `reward` under 25,000.

**Rejected.** Counting ergonomics in the comparison: it is up to 928 per outline, enough to make `if` `F`
lose to `ə-F` at a reward of 500. A reward above 1000: moves drilled one-stroke words.

## `ə` propagates: briefs give way, long rests are one stroke (`rules/vowel-key.toml`)

**Rules.** (1) A rest of two syllables or more also has a one-stroke `ə` outline (`skeleton = true`):
the rest's first consonants, its stressed vowel, every consonant after it (a consonant already down
is not pressed again), else the consonants of its stressed and last syllables: *analysis* `əTPHALS`
(was `A*PBLS`), *intuitive* `əTPHAOUFT` (beside `STRAOUF`, which has 2 keys fewer). It is one of the word's `ə` outlines, judged
first (cheapest); the plain outline stays as another way in. Its split is not recorded for the short
notation (recording it rewrote 9 symbols of the right-hand table and the aliases of 75 unrelated
outlines). A skeleton that is only a way in is placed after every plain outline. (2) A brief (an
outline in no rule's output, `Origin::Brief` with no rule candidate of the same text) gives way to the
word's `ə` outline when that has no more strokes and at most `brief_keys` (0) more keys, 9 keys at
most, unless the word's plain reading is cheaper than it and free (else `stranded` fires: *extra*
`KPRA`). The 1,000 commonest words keep their briefs (`brief_min_rank`: `-F` `of`, `S` `is`, `TP`
`if`). A memorized outline, a set brief and the `keep` list (empty) are never displaced.

**Population** (top 20,000 words by frequency): 3,102 start with a vowel, 32 of those have nothing
after it (*a*, *I*), 3,052 have a `ə` outline, 81 have none (a rest that starts `NG`: *angry*, *uncle*,
*anchor*; `V R`: *everything*; abbreviations). Classes by the best `ə` outline against the word's own
(own = brief or dodge: no rule writes it):

| class | `brief_keys` 0 (shipped) | `brief_keys` 3 |
|---|---|---|
| (a) `ə` clearly better: fewer strokes, or as many with a brief or dodge and no more keys (last column: up to 3 more) | 822 words, 1.0% of tokens | 1,321, 4.4% |
| (b) equal (same strokes, own is a rule's output) | 1,591, 5.7% | 1,092, 2.3% |
| (c) `ə` worse: more strokes than the own outline (*every* `EF`, *information* `TP-FGS`, *evidence*: the stroke cannot be typed) | 543, 0.6% | 543, 0.6% |
| pinned: memorized or a set brief | 96, 10.1% | 96, 10.1% |

Class (a) as the word's own `ə` outline, by build (top-20,000 vowel-first words; whole dictionary in
brackets: every `ə`-own word of the dictionary): `main` (dodges only) 152 (662), the reward commit 428 (2,836), this 569 (3,969). Of class
(a) left out now: 176 lose the text to a commoner word (*iraq* to *erika*, *arose* to *arrows*), 61
have a cheaper free plain reading or a second pronunciation, 14 pass the 9-key cap, 2 rank under 1,000.

| top-20,000 vowel-first words | `main` | reward commit | this |
|---|---|---|---|
| strokes per word (weighted by frequency) | 1.0191 | 1.0121 | 1.0083 |
| keys per word | 2.79 | 2.77 | 2.76 |
| own outline has a `*` (words, share of tokens) | 442, 0.53% | 413, 0.48% | 388, 0.47% |
| own outline a brief no rule writes (words, share) | 1,010, 4.94% | 970, 4.90% | 872, 4.85% |
| own outline is `ə` (words, share) | 211, 0.30% | 513, 0.50% | 664, 0.57% |

Against `main`, 515 words (0.30% of tokens) change outline (138 brief, 285 rule-written, 32 dodge to
`ə`); against the reward commit, 262 (0.12%): 98 briefs, 50 rule-written outlines, 11 dodges, 95
`ə` outlines to a one-stroke `ə` outline (or a shorter one), and 8 words lose their `ə` outline to a commoner
word's (*arose* to *arrows*). The dictionary writes 5,217,406 entries (5,214,457 before):
2,949 more, 1 outline lost (*attachable*), 110 rare words' `ə` outlines now belong to a commoner word (*ablating* `əBLĀTŊ`
to *obligate*, a skeleton). The short notation's table is unchanged.

**Practised words** (the typing history, attempts and misses only): none with 5 or more attempts changes
against the reward commit. Against `main`, *hours* (27 attempts, 70% missed), *age* (46, 76%) and
*odds* (8, 88%) change; they are the reward commit's, not this one's. *again*, *other*, *about*,
*always*, *around*, *area*, *among*, *enter*, *expect* and *already* do not move: six are memorized, the
other four are among the 1,000 commonest.

**Does not move, honestly.** The words in the brief that motivated this are mostly out of reach:
`ə` for *about* costs 5 keys against `P`'s 1, *again* 8 against 5, *always* 8 against 4, *along* 7
against 3, *almost* 8 against 4, *intuitive* `əTPHAOUFT` 9 against `STRAOUF`'s 7 (it stays beside
the brief). The gain is in the middle of the list: ranks 1,000 to 20,000.

**Measured and not shipped: `brief_keys = 3`.** Class (a) (the +3 column) as their own `ə` outline 847
instead of 613 in the top 20,000 (898 vs 664 `ə`-own words, 4,422 vs 3,969 in the dictionary), brief
words 637 instead of 872. It fails three guard tests: words that cost more than Plover's 7.6% against
7.5% (100 passages) and 8.6% against 8.5% (Gutenberg), and `-ed` family members reachable as stem +
ending 751 of 847 (88.7%, bar 90%): a promoted stem's `ə` outline has no `stem + ending` entry. At
`brief_keys = 1` the first two still fail (7.6%, 8.5%). Raising it needs the two bars moved by a tenth
of a point and the family pass to compose onto `ə` stems.

**Rejected.** No rank guard (it moves *of* `-F` to `ə-F`, *is* `S` to `ə-Z`, *if* `TP` to `ə-F`); the
skeleton that keeps only the first and last syllable's consonants (`ends`: too cryptic); `ə` for a rest
that starts no syllable and an unstressed vowel (out of steno order, unreadable).

## mother `M*URT`, debt `DEBT`, debit `DIBT` (2026-12-13)

Pinned in `rules/memorized.toml`: *mother* `M*URT` (as "muther"; *mothers* `M*URTS`), *debt* `DEBT`, *debit* `DIBT`. They displaced *murat* (`M*URT`),
*mutters* (`M*URTS`), *debt* (`D*ET`) and *debit* (`DEBT`); each keeps its other outlines.

`death` stays `T*ET`: pinning it to `D*ET` pushes the two quote-corpus tests over their bars by about 0.1 point (7.6% against 7.5%, 8.5% against 8.5%), so it waits for a decision on those bars.

## need `NĒD`, knead `NAED` (2026-12-13)

*need* took the awkward `NAED` and *knead* the proper long-E `NĒD`, which read backwards. They are swapped in `rules/memorized.toml` (*needs* `NĒDZ`, *kneads* `NAEDZ`); the quote-corpus bars still pass.

## death `D*ET`; the two quote-corpus word bars +0.2 (2026-12-13)

Pinning *death* to `D*ET` (*deaths* `D*ETS`) moves the share of words costing more keys than Plover from 7.5% to 7.6% (100 passages) and 8.5% to 8.5%+ (Gutenberg prose). The user chose the outline, so the two bars (`word_more_keys_max` first value) went from 7.5 to 7.7 and 8.5 to 8.7.

## `ə` leans in: outlines that hide the first vowel give way (`rules/vowel-key.toml`)

**Why.** `ə` still felt second class: *effect* `FET`, *appear* `PIR`, *allow* `LOU`, *achieve*
`ČEF`, *assume* `SŪM` kept an outline that drops or hides the first vowel, and their `ə` form
(`ə` + the plain rest) was only a way in. Most of these were not briefs at all but shortening
steps (`lead`, `skeleton`, `shell`, `ends`), which the previous pass never touched.

**Rules.** (1) `short`: a shortening step's outline (every step but the fold) gives way like a
brief. (2) `extra_keys` (2, was `brief_keys` 0): the `ə` outline may have that many more keys
than the outline it replaces, and `plain_bonus` (1) more when it is `ə` + the rest's plain
outline, not its one-stroke skeleton (the `ə` key forgiven: it counts as if spelt). Never more
strokes, `max_keys` 9. (3) `min_rank` 200 (was 1,000). (4) `family`: a member of a stem whose
own outline became a `ə` outline follows it (the stem's shape with the ending's keys, else its own
cheapest `ə` outline, same allowance, only into a text no commoner word wants), and the stem's `ə`
outline plus the ending's stroke is always a way in (`əFEKT/+-D`). (5) `star`: a word whose `ə`
outline a commoner word holds gets it with the star as a way in (*accept* `ə*SKEPT`, *except*
keeps `əSKEPT`): collisions go by frequency. Starred and composed ways in are placed last. (6) A
`*` dodge now gives way only to a `ə` outline with no more strokes (*officially* and *election*
had been moved to two strokes; *election* is `L*ŠN` again, one stroke).

**Curve** (top-20,000 vowel-first words against `main`; keys and strokes per 1,000 words typed,
weighted over the top-20,000 words' frequency; quote corpus: % of words over Plover's keys, 100
passages / Gutenberg, `main` 7.6 / 8.5; Lapwing 1.5 / 2.6 on `main`):

| `extra_keys`, `min_rank` | words move | tokens | keys /1000 | strokes /1000 | quote vs Plover | drilled words moved |
|---|---|---|---|---|---|---|
| 0, 1000 | 190 | 0.14% | +1.2 | 0.000 | 7.6 / 8.6 | none |
| 1, 500 | 341 | 0.31% | +3.4 | 0.000 | 7.8 / 8.7 | none |
| **2, 200 (shipped)** | **517** | **0.59%** | **+8.9** | **-0.103** | **7.8 / 8.8** (Lapwing 1.9 / 2.9) | **none** |
| 2, 100 | 521 | 0.77% | +13.4 | -0.103 | 8.0 / 9.2 | *again*, *other* |
| 3, 100 | 584 | 1.00% | +23.1 | +0.017 | 8.8 / 9.6 | *again*, *other* |

All with `plain_bonus` 1, `short`, `family`, `star` on. Rows 1, 2 and 5 were measured before rule (6) and
the family pass's commoner-word check (their stroke column is that build's; the 3/100 row's one
word with more strokes is *officially*, which (6) fixes). The bars move 7.7 -> 7.9 and 8.7 -> 8.9 (7.8% and 8.8% measured, each a hair over). README: keys per stroke by frequency 3.29 -> 3.30; two-syllable words 4.80 -> 4.83, three 4.80 -> 4.88, four or more 5.32 -> 5.47. The ergonomic ceiling of the top 1,000 moves 150 -> 151 (150.29 measured: *ahead*, *across*, *instead* now `ə` outlines).
The 2/100 row needs 8.0 / 9.2 (+0.3 / +0.5) and moves two drilled words; 3/100 needs +1.1 / +0.9.
`-ed`/`-s`/`-ing` reachability (stem + ending, 90% bar) passes at every row.

**Own outline of the top-20,000 vowel-first words** (words, share of all tokens), `main` -> now:
brief 950, 5.90% -> 708, 5.51%; shortened 316, 0.31% -> 200, 0.20%; `ə` 625, 0.50% -> 1,104,
1.06%; dodge 74 -> 75; memorized 94 (9.27%, untouched). `ə`-own words in the dictionary 3,968 ->
5,057 (390 family members). Entries 5,217,336 -> 5,220,583; no word loses its last entry; 45 `ə`
ways in change owner (a commoner word's `ə` outline: *edition* `əDIŠN` to *audition*, which
now owns it; *edition* is `*EGS` again with `E/+DIŠN` beside it).

**Practised words** (attempts, miss rate) that move: none with 20+ attempts and under 30% misses.
With 5+ attempts: *allow* (8, 12%), *enemy* (11, 18%), *effect* (10, 20%), *arrange* (7, 14%),
*agree* (27, 56%), *electric* (23, 70%), *experiment* (9, 56%), *issue* (6, 67%), *issues* (17,
76%), *ideal* (5, 40%).

**Does not move, honestly** (the cost is past 2 + 1 keys): *attention* `T-ŠN` (ə 4 keys more),
*available* `V-BL` (4), *addition* `AŠN` (4), *accept* `SEP` (its `əSKEPT` is *except*'s,
commoner; it gets `ə*SKEPT`), *affect* `AFKT` (its `əFEKT` is *effect*'s; `ə*FEKT`).

**Examples** (`main` -> now):

| word | main | now |
|---|---|---|
| *effect* | `FET` | `əFEKT` |
| *affect* | `AFKT` | `AFKT` |
| *appear* | `PIR` | `əPĒR` |
| *allow* | `LOU` | `əLOU` |
| *achieve* | `ČEF` | `əČĒF` |
| *addition* | `AŠN` | `AŠN` |
| *attention* | `T-ŠN` | `T-ŠN` |
| *available* | `V-BL` | `V-BL` |
| *election* | `əLEK/+-ŠN` | `L*ŠN` |
| *assume* | `SŪM` | `əSŪM` |
| *accept* | `SEP` | `SEP` |
| *intuitive* | `STRŪF` | `əNŪST` |
| *excuse* | `SKŪS` | `əSKŪS` |
| *anymore* | `NIM` | `əNORM` |
| *ahead* | `HAED` | `əHED` |
| *alright* | `L*RT` | `əLĪT` |
| *anybody* | `MIB` | `əNOBD` |
| *instead* | `SNED` | `əSNED` |
| *unless* | `F-LS` | `əFLES` |
| *across* | `KRÜS` | `əKROS` |
| *army* | `AERM` | `əPLI` |
| *idiot* | `ITD` | `əDĒT` |
| *agree* | `TBRAE` | `əGRĒ` |
| *impossible* | `KBOB` | `əMOBLS` |
| *upset* | `UPS` | `əSPET` |
| *immediately* | `MĒLD` | `əMĒLTD` |
| *escape* | `SKAEP` | `əSKĀP` |
| *address* | `DR*ES` | `əDRES` |
| *innocent* | `N-NT` | `əNOFNT` |
| *enemy* | `NAEM` | `əNIM` |

**Rejected.** `yield_alternates` (a commoner word that would only have a `ə` outline as a way in
yields it to a rarer word that would make it its own): moves the drilled *own* (236 attempts) to
`ə-N`, *eat* takes `ə-T` from *it*, and *it*, *its*, *earth*, *him*, *art* lose their only `ə`
outline. Kept as an off knob.

## Your entries guide the generator; `lyk deploy` rebuilds around them (2026-12-13)

The user wants to run `lyk deploy` now and then and have the solver fix the dictionary around the
entries he adds, instead of asking for a hand edit of `rules/memorized.toml` each time.

- `rules/added.json` (what `lyk add` writes) is read by the generator. A plain word's entry is its
  **preferred outline** (`Origin::Preferred`): placed before any word settles, so it is the word's
  outline and keeps exactly the strokes he gave it, but **guidance, not a lock**: the word competes
  at its full weight and keeps what it would have had as an alternate, displaced words settle again,
  families follow its shape. Memorized outlines stay what they are: locked in.
- Any other entry (names, phrases, symbols, commands) and every private `00-user.json` outline only
  reserve their stroke. Private entries never become word entries, so a name never reaches the
  generated files (which feed the public site).
- Conflicts are reported, not guessed. An added entry on another word's memorized outline wins for
  the build, as keymux types it (`00-lyk-added.json` loads first). His entries overruled four
  memorized lines (*fat* `FA*T`, *read* `RED`, *right* `ROIT`, *try* `TRI`); those lines are deleted
  from `rules/memorized.toml`, so the report no longer lists them.
- `deploy` caches the build by a hash of its inputs (source hash, entries, data files), prints a
  report against the last deploy (changed outlines, drilled words from typeladder, quote-corpus
  numbers and any bar that would fail), and keeps a snapshot for the next one. `lyk study` prints it
  without installing.
- Checked: with an empty `rules/added.json` the built files are byte-identical to the build before
  this change (only `.built`, the source hash, differs).

## The hand pins move from memorized.toml to rules/added.json (2026-12-13)

Memorized outlines are only for strokes locked in for good. The hand pins of the last days are
guidance, so they move to `rules/added.json`: *mother* `M*URT`, *mothers* `M*URTS`, *debt* `DEBT`,
*debit* `DIBT`, *death* `D*ET`, *deaths* `D*ETS`, *need* `NĒD`, *needs* `NĒDZ`, *knead* `NAED`,
*kneads* `NAEDZ`. *need* (tape-mined `NAED`) and *death* (tape-mined `T*ET`) leave
`rules/memorized.toml` too, since he now types them differently. *mothers* and *deaths* need their
own entries: their family shape is `-TZ`, which cannot be pressed.

Measured against the build of main before this change (raw keys): the ten words keep their
outlines; they gain alternates (*mother* `PHOER`, *debt* `TKET`, *need* `TPHAOEUD` ...) and lose a
few short forms (*mothers*' `PHO*RDZ`, *death*'s `TKEGT`), since a preferred word gets none. The
other 97 words whose outline changed follow his existing `lyk add` entries, now that the generator
sees them: *read* `RAED` takes its family (*reading* `RAEGD`, *reader* `RAERD`), *right* `RĪT`,
*try* `TRĪ`, *lone* `LŌN`, and their knock-on; *det* loses `TKET` to *debt*'s kept outline.

Two guards move with it, as for *death* before: measured against main after the vowel-key change,
the share of Gutenberg words costing more keys than Plover goes from 8.8% to 8.95% (495 to 501 of
5,596), and keys per word from 3.331 to 3.338, because the generator now builds on his entries
(*right* `RĪT` over `ROIT`, *try* `TRĪ` over `TRI`, *read* `RAED` and its family). The Gutenberg
bar goes from 8.9 to 9.1 and the keys-per-word guard's base from 3.272 to 3.338 (2% slack kept).
The 100-passage numbers stay under their bars (7.89% against 7.9).

## pr- words: one shape, PR + the stressed vowel (2026-12-14)

The user: "There are some outlines I hate so much ... `protect`, `product` etc: this family has
multiple terrible ways of spelling each and it's so easy to get it all wrong." Measured on main:
*protect* `PLEKT` (a set brief chosen for comfort), *protected* `PR*TD`, *protects* `PREKZ`,
*protection* `PR-ŠN`, *protective* `PR-FT`, *production* `P-ŠN`, *productive* `POFKTD`. One family
used vowel-less skeletons, `ends` forms, star dodges and gold briefs side by side, so no member
predicted another. His practice data agrees: *protect* 48% misses, *provide* 62%, *process* 55%,
*progress* 62%, *proper* 56%.

**The rule** (`pr` step, `rules/plover.toml`, `Rules::pr_split`; page `site/reference/pr-words.json`):
a word of two syllables or more among the 15,000 commonest, spelt *pr-* and starting with P R (or
*per-*/*pur-* and P plus an r-coloured vowel), is one stroke: `PR` (or `P`), the stressed vowel as
heard, every consonant after the first vowel (keys already down not pressed again); where they land
out of steno order, the stressed syllable's onset is left out if that puts fewer out of order.
The prefix's own vowel is never written; the stressed vowel tells the words apart.

- It counts six keys cheaper (`PR_DISCOUNT`), so it beats the word's own briefs and short forms; a
  pr word gets no bonus short form. A family member's shape counts two keys cheaper than that, so
  the family follows its stem (*protected* `PREBGTD`, *products* `PRUBGZ` after memorized `PRUBG`).
- It leaves alone a commoner word's plain reading (*price* keeps `PRAOEUS`) unless that word is
  memorized, and any stroke a word with no pronunciation has from a gold dictionary (without this,
  *purities* and *preact* lost their only entry).
- Not offered for a memorized word. Set briefs kept short: *perfect* `P-F`, *perfectly* `P-FL`,
  *president* `PREZ`, *project* `PROBGT` (tape: 40), *progress* `PROG` (tape: 22), *percent* `PERS`
  (keeps the 100-passage bar), *probably* `PR-BL` (tape: 15; the rule's `PROBL` stays *probable*'s,
  94 on the tape). *protect*'s comfort brief `PHREBGT` is gone: it is `PREBGT` by the rule.

| Word | Before | After |
|---|---|---|
| protect / protected / protects / protecting | `PHREBGT` `PR*TD` `PREBGZ` `PHREGT` | `PREBGT` `PREBGTD` `PREBGTS` `PREGT` |
| protection / protective / protector | `PR-GS` `PR-FT` `PRERBGT` | `PREBGS` `PREFBGT` `PRERBGT` |
| production / productive / products | `P-GS` `POFKTD` `PRUBGZ` | `PRUBGS` `PRUFBGT` `PRUBGZ` |
| professional / profession / professor | `PR-PBL` `PR-PB` `PR-R` | `PREFLGS` `PREFGS` `PREFRS` |
| perform / performed / performance | `P-FRPL` `P-FRPLD` `P-FRPBS` | `PORPL` `PORPLD` `PORPBLS` |
| previous / previously | `PR-S` `PR-LS` | `PRAOEFS` `PRAOEFLS` |
| permission / pressure / privacy | `PH-GS` `PR-RB` `PR-FS` | `PEURPLGS` `PRERB` `PRAOEUFS` |
| project / president / perfect | `PROPL` `PREZ` `P-F` | `PROBGT` `PREZ` `P-F` (briefs) |

Measured against main (`7f816a4`; raw keys, frequency-weighted, a word's outline = its best
primary-class entry):

- The 340 words of the top 15,000 spelt *pro-, pre-, per-, pur-, pri-, pra-, pru-*: 153 change.
  Per 1,000 of them typed: keys 5,138 -> 5,630 (+9.6%), strokes 1,005.6 -> 1,006.3.
- Whole dictionary, per 1,000 words typed: keys 3,489.6 -> 3,492.7 (+0.09%), strokes 1,013.7 ->
  1,013.7. 338 words change outline: pr words outside the list and 53 knock-ons, most a freed
  vowel-less stroke taken by another word (*medication* `PH-GS`, *approximately* `PR-L`).
- No word loses all its entries; 391 fewer entries (the pr words' bonus short forms). 25 rare words
  go from one stroke to two (*prophet* `PROF/+-T`: *profit* and *prostitute* hold `PROFT`,
  `PRO*FT`; *pedro* `PAE/+TKROE`: *persuaded* takes `PA*EURD` as *persuade* + `-D`).
- Quote corpus, more keys than Plover: 100 passages 96 of 1,216 (7.89%, bar 7.9, as on main);
  Gutenberg 504 of 5,595 (9.01%, bar 9.1; main 500). No bar moves.
- README: keys per stroke overall 3.31 -> 3.32; by frequency for 2 / 3 / 4+ syllables
  4.83 -> 4.84, 4.88 -> 4.93, 5.47 -> 5.53.
- The rule's stroke reserves the word's gold briefs within three keys for its extras at their full
  cost (the discount does not narrow them), so *professional* keeps `PREPBL`, *prison* `PREUPB`.
  Tape strokes that now type another word: *protect*'s `PHREBGT` (38 on the tape) is *marquette*'s
  skeleton `MREKT` (said 291 times, too common to be barred); *project*'s `PROEBGT` (12) is an
  extra of *protect*.

Memorized words are not moved: *product* `PRUBG`, *provide* `PR-FD`, *produce* `PROU`, *process*
`PROS`, *problem* `PRO*B`, *program* `PRAPL`, *property* `PROT`, *prove* `PROF` stay exceptions to
the rule with their families following them. The only drilled word (20+ attempts, under 30% misses)
in the neighbourhood is *program*, memorized, unchanged.
