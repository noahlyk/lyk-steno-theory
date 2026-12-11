// Tests the stroke-to-text engine against the real data: `node site/test.mjs`.

import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createEngine } from './js/engine.js';
import { formatStroke, parseOutline, parseStroke } from './js/steno.js';
import { rawBits, rawText, setNotation, shortOutline, strokePieces, toRaw } from './js/notation.js';
import { classify, classifyList } from './js/hovermatch.js';
import { store } from './js/store.js';
import { normalise } from './js/mydrills.js';
import { mergeTests } from './merge.test.mjs';
import { keymapTests } from './keymap.test.mjs';

const root = dirname(fileURLToPath(import.meta.url));
const read = (p) => JSON.parse(readFileSync(join(root, p), 'utf8'));
const engine = createEngine({ dict: read('data/engine.json'), joins: read('data/joins.json'), chart: read('data/chart.json') });
const words = read('data/words.json').words;

const errors = [];
const strokes = (o) => parseOutline(o);
const say = (o) => engine.translate(strokes(o)).text;
const expect = (what, got, want) => { if (got !== want) errors.push(`${what}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`); };

// the join key decides word or ending
expect('+-D alone', say('+-D'), 'ed');
expect('ED/+-D', say('ED/+-D'), 'ended');
expect('-D', say('-D'), 'do');
expect('ED -D are two words', engine.translate([...strokes('ED'), ...strokes('-D')]).text, 'end do');
// no entry for the run: the stem and the ending still compose, with the silent e dropped
expect('have + ing', say('SR/+-G'), 'having');
expect('and + er', say('SKP/+-R'), 'ander');
// the lone star is the smart undo, a command that types nothing
expect('* is a command', engine.translate(strokes('*')).text, '⟨undo⟩');
// reserved marks: text outside the braces, an escaped brace, and a carried capital type as written
expect('quotes', say('KW-GS/KAT/KR-GS'), '"cat"');
expect('glued paren', say('KAT/P*PB/KAT'), 'cat(cat');
expect('braces', say('KAT/TPR-BGT/KAT/TPR*BGT'), 'cat {cat}');
// a stroke nothing reads
expect('empty', engine.translate([]).text, '');

// every outline the lookup shows for a word reads back as that word (a few outlines are shared
// by two words, and the dictionary chose one of them)
let total = 0;
let wrong = 0;
for (const [word, outlines] of Object.entries(words)) {
  for (const o of outlines) {
    if (!strokes(o)) continue; // the number bar (`#KOPL`) is not on the board
    total += 1;
    if (!engine.accepts(word, strokes(o))) {
      wrong += 1;
      if (wrong <= 10) errors.push(`${word}: ${o} reads as ${JSON.stringify(say(o))}`);
    }
  }
}
if (wrong / total > 0.02) errors.push(`${wrong} of ${total} outlines do not read back as their word`);

// the vowel key `ə` (typed `'` too): a key of its own on a word's first stroke, read like any other key
{
  const weak = parseStroke('əTABG');
  expect('steno: əTABG has the vowel key', weak && [...weak].sort().join(' '), '-B -G A T- ə');
  expect('steno: əTABG round-trips', weak && formatStroke(weak), 'əTABG');
  expect("steno: 'TABG is typed for əTABG", formatStroke(parseStroke("'TABG")), 'əTABG');
  expect('steno: +əTABG keeps both keys in order', formatStroke(parseStroke('+əTABG')), '+əTABG');
  expect('steno: ə alone is the vowel key', formatStroke(parseStroke('ə')), 'ə');
  expect("steno: a bare ' is no stroke", parseStroke("'"), null);
  expect('steno: ə after the keys is no stroke', parseStroke('TABGə'), null);
  expect('notation: əTABG raw round-trips', rawText(rawBits('əTABG')), 'əTABG');
  expect("notation: 'TABG raw is əTABG", rawText(rawBits("'TABG")), 'əTABG');
  expect('notation: ə comes after #', rawText(rawBits('ə#S')), '#əS');
  expect('notation: ə alone is the vowel key', rawText(rawBits('ə')), 'ə');
  expect("notation: a bare ' is no stroke", rawBits("'"), null);
  // an engine whose dictionary has a vowel-key outline reads it as its word, and as a stem a join stroke goes on from
  const tiny = createEngine({ dict: { d: { attack: ['əTABG'] }, p: {}, s: {} }, joins: {}, chart: read('data/chart.json') });
  const sayTiny = (o) => tiny.translate(parseOutline(o)).text;
  expect('engine: əTABG is the entry', sayTiny('əTABG'), 'attack');
  expect('engine: əTABG/+-S goes on from the entry', sayTiny('əTABG/+-S'), 'attacks');
  expect('engine: a vowel-key stroke no entry has reads as its vowel, then its keys', sayTiny('əPART'), `a${sayTiny('PART')}`);
  expect('engine: TABG is not the vowel-key entry', tiny.accepts('attack', parseOutline('TABG')), false);
}

// any way of writing it passes, and an unrelated stroke does not
expect('accepts a backup', engine.accepts('walking', strokes(engine.outlinesOf('walking').at(-1))), true);
expect('refuses a wrong word', engine.accepts('walking', strokes('KAT')), false);
expect('prefix: the stem of a word', engine.prefixOf('ended', strokes('ED')), true);
expect('prefix: nothing typed', engine.prefixOf('ended', []), true);
expect('prefix: wrong', engine.prefixOf('ended', strokes('KAT')), false);

// what an outline is defined as, in Plover's syntax where there is one
const def = (o) => engine.define(strokes(o));
expect('* defined as undo_or', def('*').text, '{:undo_or:Control_L(BackSpace)}');
expect('+-D is {^ed}', def('+-D').text, '{^ed}');
expect('+-G is {^ing}', def('+-G').text, '{^ing}');
expect('TP-PL is {.}', def('TP-PL').text, '{.}');
expect('ED/+-D is the word', def('ED/+-D').text, 'ended');
expect('ED/+-D is an entry', def('ED/+-D').how, 'entry');
expect('SKP/+-L is read back, not an entry', def('SKP/+-L').how, 'guess');

// what hover.js may put a board on (the same dictionary shape data.js builds)
{
  const dict = { words: new Map(), reverse: new Map() };
  for (const [w, outs] of Object.entries(words)) {
    const typable = outs.filter((o) => !o.includes('#'));
    if (!typable.length) continue;
    dict.words.set(w, typable);
    for (const o of typable) dict.reverse.set(o, [...(dict.reverse.get(o) ?? []), w]);
  }
  const hit = (what, text, want) => expect(`hover ${what}`, classify(text, dict), want);
  hit('word ends', 'ends', words.ends[0]);
  hit('word girls (best outline only)', 'girls', words.girls[0]);
  hit('word with spaces round it', ' ends ', words.ends[0]);
  hit('outline KAT (a real entry)', 'KAT', 'KAT');
  hit('outline TKPWAEUPL', 'TKPWAEUPL', 'TKPWAEUPL');
  hit('outline ED/+-D', 'ED/+-D', 'ED/+-D');
  hit('suffix stroke -D', '-D', '-D');
  hit('left-hand pattern S-', 'S-', 'S-');
  hit('the star', '*', '*');
  hit('English in capitals AND', 'AND', null);
  hit('English in capitals NOTE', 'NOTE', null);
  hit('a one-letter key name A', 'A', null);
  hit('bare key group TKPW (not an entry)', 'TKPW', null);
  hit('empty stroke between slashes', 'A//B', null);
  hit('lone join key', '+', null);
  hit('lone hyphen', '-', null);
  hit('hyphenated English', 'E-MAIL', null);
  hit('a word the dictionary lacks', 'zzzzqx', null);
  hit('a sentence', 'ends the line', null);
  hit('mixed case', 'Ends', null);
  hit('a number', '12', null);
  hit('a one-letter word', 'a', null);
  hit('code-ish text', 'foo()', null);
  hit('a path', 'rules/words.toml', null);
  expect('furniture word in a cell', classify('no', dict, true), null);
  expect('furniture word in code', classify('no', dict, false), words.no[0]);
  const list = classifyList('ends, girls', dict, true);
  expect('list pieces', list?.map((p) => `${p.outline ? 'W' : 's'}:${p.text}`).join('|'), 'W:ends|s:, |W:girls');
  expect('list with a non-match', classifyList('ends, zzzzqx', dict), null);
  expect('prose is not a list', classifyList('ends the line', dict), null);
  expect('plain separator-only', classifyList(', ', dict), null);
}

// the `!name` opt-out (js/lesson.js): only on lower-case words, where it means something, and never
// on an outline or a word the page teaches as a chip
for (const dir of ['reference', 'lessons']) {
  for (const f of readdirSync(join(root, dir)).filter((x) => x.endsWith('.json'))) {
    const text = readFileSync(join(root, dir, f), 'utf8');
    for (const m of text.matchAll(/`!([^`]+)`|\{\{!([^}]+)\}\}/g)) {
      const w = m[1] ?? m[2];
      if (!/^[a-z][a-z' -]*$/.test(w)) errors.push(`${dir}/${f}: opt-out !${w} is not a lower-case word (opt-outs only matter on words)`);
    }
  }
}

// a run with the keys shown counts as a run but never sets the best
store.recordRun('t-peek', { accuracy: 80, wpm: 30, pass: 90 });
const peeked = store.recordRun('t-peek', { accuracy: 100, wpm: 60, pass: 90, assisted: true });
expect('assisted run: best untouched', JSON.stringify([peeked.best, peeked.wpm, peeked.runs]), "[80,30,2]");
expect('assisted run: still passes', store.recordRun('t-peek', { accuracy: 95, wpm: 20, pass: 90, assisted: true }).passed, true);

// the personal drill file (js/mydrills.js): a bad outline is dropped, a note kept, a wrong version refused
const mine = normalise({ v: 1, items: [{ p: 'late', o: ['HRAET'], w: 'late', n: 'you often add -T' }, { p: 'x', o: ['nope'], w: 'x' }], pairs: [] });
expect('my drills: kept items', JSON.stringify(mine?.items), JSON.stringify([{ p: 'late', o: ['HRAET'], w: 'late', n: 'you often add -T' }]));
expect('my drills: wrong version', normalise({ v: 2, items: [] }), null);

// lyk's notation (js/notation.js) with the real table: a known split as it splits, any other as the table reads it
setNotation(read('data/notation.json'));
expect('notation: a sound-built outline is short', shortOutline('TPHRAOEUT'), 'FLĪT');
expect('notation: a brief is written as the table reads it', shortOutline('TPHAEPL'), 'NAEM');
expect('notation: a stroke no entry has, as the table reads it', shortOutline('TKPWR-P'), 'GR-P');
expect('notation: a join stroke, as the table reads it', shortOutline('+TKU'), '+DU');
expect('notation: a short form split by its sounds', shortOutline('TPHRA*EUTS'), 'NRĀ*TS');
expect('notation: a T struck inside the -GS it comes before is written with it', shortOutline('TPHAEUGTS'), 'NĀTŠN');
expect('notation: a key whose letter is not its sound stays its key', shortOutline('SAOEPLS'), 'SĒMS');
// a known split that is a key each where the table would group the keys (`ORB`, not `OŠ`): listed as itself
const plain = Object.entries(read('data/notation.json').outlines).find(([raw, short]) => raw === short)?.[0];
expect('notation: a known split that is a key each stays raw', plain && shortOutline(plain), plain);
expect('notation: a join, each stroke short', shortOutline('A/+KHAOEF'), 'A/+ČĒF');
expect('notation: a number-key stroke by the table', strokePieces(rawBits('#TPH-PB')).map((p) => p.text).join(''), '#N-N');
expect('notation: the table names a brief NAEM', strokePieces(rawBits('TPHAEPL')).map((p) => p.text).join(''), 'NAEM');
// a one-letter symbol wraps around one-letter symbols where that is fewer letters: V (S R) around X (K P)
expect('notation: V wraps around X', strokePieces(rawBits('SKPRAELG')).map((p) => p.text).join(''), 'VXAELG');
expect('notation: V keeps its keys apart', strokePieces(rawBits('SKPR')).map((p) => p.keys).join(','), `${rawBits('SR')},${rawBits('KP')}`);
expect('notation: never around a lone key', strokePieces(rawBits('STRAEUT')).map((p) => p.text).join(''), 'STRĀT');
for (const typed of ['VXAELG', 'SXRAELG', 'SKPRAELG']) expect(`notation: ${typed} reads as SKPRAELG`, toRaw(typed), 'SKPRAELG');
// input: raw and short both, ASCII where it reads no other keys, the star after a mark
for (const [typed, raw] of [['TPHRAOEUT', 'TPHRAOEUT'], ['FLĪT', 'TPHRAOEUT'], ['NAEM', 'TPHAEPL'], ['ORB', 'ORB'], ['OSH', 'ORB'],
  ['#N-N', '#TPH-PB'], ['A/+ČĒF', 'A/+KHAOEF'], ['A / +CHĒF', 'A/+KHAOEF'], ['NĪ*T', 'TPHAO*EUT'], ['WISH', 'WEURB'], ['TPHAEPL', 'TPHAEPL']]) {
  expect(`notation: ${typed} reads as ${raw}`, toRaw(typed), raw);
}
expect('notation: not a stroke', toRaw('NAEQ'), null);
// the vowel key `ə` before the keys, raw or short, typed `ə` or `'`
for (const [typed, raw] of [['əTABG', 'əTABG'], ['əTAK', 'əTABG'], ["'TAK", 'əTABG'], ['əWĀ', 'əWAEU'], ['əPHER/+KA', 'əPHER/+KA']]) {
  expect(`notation: ${typed} reads as ${raw}`, toRaw(typed), raw);
}
expect('notation: əWAEU is written əWĀ', shortOutline('əWAEU'), 'əWĀ');
expect('notation: the vowel key is its own piece', strokePieces(rawBits('əWAEU')).map((p) => p.text).join('|'), 'ə|W|Ā');
// every outline written its own way reads back as itself
for (const [raw, short] of Object.entries(read('data/notation.json').outlines)) {
  if (toRaw(short) !== raw) { errors.push(`notation: ${short} reads as ${toRaw(short)}, not ${raw}`); break; }
}
setNotation(null);
expect('notation: with no table, raw', shortOutline('TPHRAOEUT'), 'TPHRAOEUT');

// merged keys on the board (js/merge.js, its tests in merge.test.mjs)
errors.push(...mergeTests());
// the physical keyboard mapping and the board layout (keymap.test.mjs)
errors.push(...keymapTests());

for (const e of errors) console.error('FAIL', e);
console.log(`engine: ${total} outlines read back (${wrong} differ), ${errors.length} failures`);
process.exit(errors.length ? 1 : 0);
