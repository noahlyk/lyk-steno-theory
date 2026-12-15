# lyk-steno-theory

**[Learn lyk with the interactive lessons →](https://noahlyk.github.io/lyk-steno-theory/)**

[Lookup](https://noahlyk.github.io/lyk-steno-theory/#/lookup) ·
[Key chart](https://noahlyk.github.io/lyk-steno-theory/#/chart) ·
[Practice layout](https://noahlyk.github.io/lyk-steno-theory/#/keys) ·
[Reference](https://noahlyk.github.io/lyk-steno-theory/#/ref)

**lyk is steno with explicit word boundaries.** Every stroke after a word's first carries a join key
(`+`), so a stroke without it always starts a word. Continuation strokes are separate from words, so
a suffix can be as short as `-G` or `-D` without being read as a word, and a stem can overlap a
word: `-D` is *do*, `ED/+-D` is *ended*.

The program generates the dictionary (steno JSON) from phonetic rules, measured against Plover and
Lapwing. Rust, rules as data. American English only.

## Where lyk stands

Overall: keys per stroke across all words, weighted by how often each word is said.

<!-- lyk:overall-table:start -->
| Theory | Keys/Stroke, weighted by how often each word is said |
|---|---|
| Lyk | 3.32 |
| Plover | 3.57 |
| Lapwing | 3.94 |
<!-- lyk:overall-table:end -->

The number combines keys per stroke at each syllable count with the share of typed words at that
syllable count ([the full benchmarks](#full-benchmarks)). Generated and checked by
`score --check-readme`.

Briefs: a brief may be a memorized shortcut (`it` on `T-`) or drop a sound (`good` on bare `AOD`); it
may not take only part of a key combination the rules use together for one sound. Rule:
[briefs](https://noahlyk.github.io/lyk-steno-theory/#/ref/briefs).

## Documentation

[The site](https://noahlyk.github.io/lyk-steno-theory/) (source in [`site/`](site/README.md), deployed
from `main`) has 20 lessons with an on-screen board and chord drills, and the
**[Reference](https://noahlyk.github.io/lyk-steno-theory/#/ref)**: every rule, table, command and
mechanism, searchable (start at the [cheat sheet](https://noahlyk.github.io/lyk-steno-theory/#/ref/cheatsheet)).
Maintainer logs: [`docs/decisions.md`](docs/decisions.md), [`docs/roadmap.md`](docs/roadmap.md). The
numbers on this page have no other page.

## Install

The binary is `lyk`. Needs a Rust toolchain.

```
make install                   # to /usr/local/bin (PREFIX=/usr and DESTDIR work; make uninstall removes it)
make pkg && sudo pacman -U dist/lyk-steno-theory-*.pkg.tar.zst   # Arch package of this checkout (or makepkg -si)
```

Or unpack a release tarball (`lyk-VERSION-ARCH.tar.gz` on the releases page) and copy `lyk` onto
your `PATH`. Then, from any folder: `lyk fetch`, `lyk build`, `lyk deploy` (hands the
dictionary to [keymux](https://github.com/noahlyk/keymux) and to typeladder, each only when installed). `lyk where` shows the folders in use.

Installed, data lives in `${XDG_DATA_HOME:-~/.local/share}/lyk/data` and build output in
`${XDG_STATE_HOME:-~/.local/state}/lyk/out`; in a checkout, `data/` and `out/`. `LYK_DATA`, `LYK_OUT` or
`--data DIR` override either ([install and paths](https://noahlyk.github.io/lyk-steno-theory/#/ref/build-and-files/install-and-paths)).
`make check` runs what CI runs.

## Use

In a checkout write `cargo run --release --` for `lyk`. Every command, option and data source:
[Reference, Build and files](https://noahlyk.github.io/lyk-steno-theory/#/ref/build-and-files).

```
lyk fetch                          # download the data (safe to re-run), the other theories included
lyk build                          # briefs + rules -> out/lyk/02-lyk-*.json, keys in the short notation (--raw: raw keys, for Plover; --report: every diagnostic and the cost tables)
lyk deploy                         # build, then each installed target: keymux (validate, copy into ~/.config/keymux/steno/lyk (--to), with the solver plugin and no backups), typeladder (dictionaries/lyk.codes.json)
lyk deploy --only keymux           # one target (also --only typeladder, --no-keymux, --no-typeladder)
lyk deploy --rollback              # put back the files the last deploy replaced
lyk where                          # the version and the folders in use
lyk score --check-readme           # do this README's tables still match? (--write-readme rewrites a stale one)
lyk lookup "everybody's"           # a word, phrase or stroke, from the built dictionary, next to Plover and Lapwing (--all: every outline, not the best and six others)
lyk translate -t stened -f essay.txt  # English to strokes, fewest strokes (phrases, grammar); columns on a terminal, plain strokes when piped (-t: a theory, a .json/.rtf file or a folder, repeatable, later overrides; ? = not found, --spell fingerspells; -t list, --pretty, --strokes, --tsv)
lyk inventbrief lyk                # invent a brief for a word, name or phrase: the free outlines the generator would offer, and the rules/briefs.toml line (--sounds "L IH1 K", --all)
lyk verify-lookup                  # simulate keymux (entry, else solver) on every outline lookup lists (--full: all)
lyk resolve STKPW                  # lookup, but forces stroke notation: a stroke not in the dictionary reads as what the solver types
lyk solve KOPL/+PU/+TER            # every reading of a run (stroke notation, not a word), cheapest first
lyk explain moon                   # which rules wrote a word
lyk mistakes --drill               # misstrokes on the steno tape, and a personal drill set for the site
lyk quote                          # a random quote stroked in all three theories
```

`lyk -h` lists only the everyday commands (`lookup`, `explain`, `inventbrief`, `build`, `add`, `deploy`, `study`, `fetch`, `where`,
`mistakes`); the others here are maintainer tools, hidden from that list but named at the bottom of
`lyk --help`, and they work as before. With no word, `lookup`, `resolve`, `explain`, `ergonomics`, `paths`
and `family` open an interactive session. `--rules FILE` and `--briefs FILE` use your own rules and briefs. [`tools/`](tools/README.md)
has scripts for measuring what a change did to the built dictionary.

A word with no entry? `lyk add vias` suggests free outlines (built on the word's own outlines, then the generator's best few single strokes and two-stroke splits such as `PIX/+EL`) and saves your pick at once (kept in
`rules/added.json`; `--private` keeps it on your machine). `lyk add --remove <outline>` unbinds one.
The next `lyk deploy` folds your entries into the generator: a plain word's entry becomes its
preferred outline and the rest of the dictionary is solved around it (displaced words get new
outlines, families follow, the old outline stays as another way in); it rebuilds only when something
changed and prints a short report of what moved, any conflict, and the quote-corpus numbers before
and after. `lyk study` prints the report without installing.

## Practice

The typing test moved to its own package, [typeladder](https://github.com/noahlyk/typeladder): an
adaptive word feed that grows your vocabulary from Monkeytype's lists (200, 1k, 5k ...) for any
steno theory, text expander or plain typing. `lyk deploy` gives it lyk's outlines
(`~/.config/typeladder/dictionaries/lyk.codes.json`) for its hints and `lookup`. Your old progress:
`typeladder import --from-lyk` (from a checkout: `--lyk-state out`). `lyk practice` and `lyk vocab`
now only print this pointer.

## Full benchmarks

Basis: the 100,000 most common words that Plover or Lapwing write and that have a pronunciation on
record (CMUdict, or a translated fallback from MFA or WikiPron; see
[spelling mode](https://noahlyk.github.io/lyk-steno-theory/#/ref/spelling-mode)). The rules write
99.9% of them. The table gives the share written as Plover or Lapwing writes them (ignoring the
join key and the `KWR` or star they put on a continuation stroke, which the join key replaces):

<!-- lyk:score-table:start -->
| Syllables | Same as Plover or Lapwing | Plover | Lapwing | Keys/Stroke (Lyk) | Keys/Stroke (Plover) | Keys/Stroke (Lapwing) |
|---|---|---|---|---|---|---|
| 1 | 89% | 77% | 82% | 5.59 | 5.65 | 5.84 |
| 2 | 59% | 44% | 51% | 6.17 | 4.90 | 5.25 |
| 3 | 37% | 25% | 31% | 6.19 | 4.78 | 5.14 |
| 4+ | 23% | 17% | 18% | 6.45 | 4.94 | 5.18 |
<!-- lyk:score-table:end -->

Keys/Stroke above counts each distinct word once. With each word counted as many times as it is
said:

<!-- lyk:usage-table:start -->
| Syllables | Keys/Stroke (Lyk, by frequency) | Keys/Stroke (Plover, by frequency) | Keys/Stroke (Lapwing, by frequency) |
|---|---|---|---|
| 1 | 2.90 | 3.19 | 3.59 |
| 2 | 4.84 | 4.70 | 5.00 |
| 3 | 4.93 | 4.92 | 5.25 |
| 4+ | 5.53 | 5.22 | 5.48 |
<!-- lyk:usage-table:end -->

One-syllable figures drop for every theory under this weighting: a few common short words (*the*,
*a*, *to*, *of*) dominate real typing.

Share of each syllable count, counting each distinct word once:

<!-- lyk:syllable-words-table:start -->
| Syllables | Share of distinct words |
|---|---|
| 1 | 27% |
| 2 | 41% |
| 3 | 22% |
| 4+ | 10% |
<!-- lyk:syllable-words-table:end -->

...then weighted by how often each word is said:

<!-- lyk:syllable-usage-table:start -->
| Syllables | Share of words actually said |
|---|---|
| 1 | 80% |
| 2 | 15% |
| 3 | 4% |
| 4+ | 1% |
<!-- lyk:syllable-usage-table:end -->

[The overall number](#where-lyk-stands) combines the two frequency-weighted tables (share of typed
words per syllable count, keys per stroke at each), so it tracks one- and two-syllable words.

Longer words differ mostly where Plover and Lapwing have a brief, and where Lyk writes a bare `+-R`
for an `-er` they write `*ER`. `mismatches --syllables N --after 1500` lists the rest.

`build` on the words all three dictionaries write, strokes and keys per word:

| | Strokes | Keys |
|---|---|---|
| Lyk | 1.003 | 3.281 |
| Plover | 1.040 | 3.722 |
| Lapwing | 1.042 | 4.119 |

By word frequency (`build` prints this): keys per word weighted by how often each word is said,
then the share of the band's words (each counted once) that are a single stroke:

| Words | Share of all words said | Lyk | Plover | Lapwing | One stroke (Lyk) | Plover | Lapwing |
|---|---|---|---|---|---|---|---|
| top 100 | 58% | 2.12 | 2.48 | 2.91 | 100% | 100% | 100% |
| 100 to 1,000 | 28% | 4.40 | 4.80 | 5.16 | 100% | 98% | 98% |
| 1,000 to 5,000 | 10% | 5.48 | 6.17 | 6.45 | 99% | 83% | 81% |
| 5,000 to 10,000 | 2.3% | 5.99 | 7.25 | 7.66 | 98% | 61% | 59% |
| 10,000 to 20,000 | 1.2% | 6.80 | 8.14 | 8.57 | 93% | 43% | 42% |
| 20,000 to 50,000 | 0.6% | 7.37 | 8.91 | 9.29 | 82% | 28% | 29% |
| 50,000 to 100,000 | 0.1% | 8.23 | 9.86 | 10.15 | 66% | 16% | 19% |

The top hundred words are briefs in all three, so the dictionaries are close there; the rules move
the rest. Lyk's keys per word are lower than Plover's in every frequency tier. Past rank 5,000 the
one-stroke share is what moves: every word gets its one-stroke consonant skeleton ([how
short](https://noahlyk.github.io/lyk-steno-theory/#/ref/brevity)), so a word ranked 10,000-20,000 is
one stroke 93% of the time, against 43% in Plover. Primary outlines are settled by one global
optimization over all candidates ([briefs](https://noahlyk.github.io/lyk-steno-theory/#/ref/briefs)).

Counting notes: the join key on every continuation stroke is counted, and a Plover outline is
counted only when Lapwing has it too (Plover's `main.json` has misstrokes such as `O` for *to* and
`SP` for *and* that would make it look a third of a key cheaper). Some words take a star form because
another, more valuable word won the plain outline (`site` and `sight`, `don` and `done`); `build
--report` lists the commonest. 371 of the 100,000 words cannot be written by these rules yet, nearly
all names and interjections (`hm`, `schmidt`, `vlad`). `build` also writes 5,033,547 `+`-joined backup
entries (`build` + `+-G` is `building`, `UPB/+KHRAOER` is `unclear`, `TAEU/+-BL` is `table`; a median of
55 per word), a test set that `deploy` does not ship ([ways to
join](https://noahlyk.github.io/lyk-steno-theory/#/ref/ways-to-join),
[syllables and folding](https://noahlyk.github.io/lyk-steno-theory/#/ref/syllables)).

Run `lyk score --check-readme` before committing a rules change to catch drift in these tables.

## License

[GPL-3.0-or-later](LICENSE): free software; you may use, change and share it, and anything you
distribute that is derived from it must be released under the same license with its source. Credits
for derived files and the licenses of the data `lyk fetch` downloads are in [NOTICE](NOTICE).
