// The phrasing grammar's composer: pick a starter, an auxiliary, "not" and a verb, see the one
// stroke and the phrase it writes. The strokes are not computed here: they come from
// data/grammar.json, which tools/site_data.py writes from the built dictionary's 02-lyk-phrasing.json
// and rules/grammar.toml. This file only works out the English text of a choice, and check.mjs
// proves every choice's text is a phrase in that file, and every phrase is reachable.

import { createBoard } from './board.js';
import { el } from './dom.js';
import { chip } from './lesson.js';
import { parseBarStroke } from './steno.js';
import { grammar } from './data.js';

const beForm = (person, past, neg) => {
  if (past) { const w = person === '2' || person === 'pl' ? 'were' : 'was'; return neg ? `${w}n't` : w; }
  const w = { '1s': 'am', 2: 'are', pl: 'are' }[person] || 'is';
  return neg ? (w === 'am' ? 'am not' : `${w}n't`) : w;
};

/** Every auxiliary choice: [vowel keys, past?, label]. */
export function auxChoices(g) {
  const out = [['', false, 'present'], ['', true, 'past (E)']];
  for (const [, keys, pres, past] of g.modals) {
    out.push([keys, false, `${pres} (${keys})`]);
    if (past) out.push([keys, true, `${past} (${keys}E)`]);
  }
  return out;
}

/** The English a choice writes, or null where the grammar writes nothing. `verb` is null, a base verb, or be/have/have been.
 *  `question` writes it in question order (the number bar down): `can you`, `isn't it`, `do you think`. */
export function phraseText(g, who, modalKeys, past, neg, verb, question = false) {
  return question ? questionText(g, who, modalKeys, past, neg, verb) : statementText(g, who, modalKeys, past, neg, verb);
}

/** `shall not` and `am not` split around the starter: `shall I not`, `am I not`; everything else leads: `isn't it`. */
const around = (aux, subject) => (aux.endsWith(' not') ? `${aux.slice(0, -4)} ${subject} not` : `${aux} ${subject}`);

/** The question form of a choice: only an auxiliary opens a question, so the verb alone takes do (`do you have`,
 *  `did he say`) and have been keeps its own have (`have you been`). Mirrors `Build::question_words` in src/phrases/grammar.rs. */
function questionText(g, who, modalKeys, past, neg, verb) {
  const [subject, , person] = who;
  const third = person === '3s';
  const modal = g.modals.find((m) => m[1] === modalKeys) ?? null;
  if (modal && past && modal[3] === null) return null;
  if (subject === 'there' && verb && !['be', 'have been'].includes(verb)) return null;
  if (modal) {
    const aux = neg ? (past ? modal[5] : modal[4]) : (past ? modal[3] : modal[2]);
    return [around(aux, subject), ...(verb ? [verb] : [])].join(' ');
  }
  const d = past ? 'did' : third ? 'does' : 'do';
  const does = around(neg ? `${d}n't` : d, subject);
  if (!verb) return subject === 'there' ? null : does;
  if (verb === 'be') return around(beForm(person, past, neg), subject);
  if (verb === 'have') return `${does} have`;
  if (verb === 'have been') {
    const h = past ? 'had' : third ? 'has' : 'have';
    return `${around(neg ? `${h}n't` : h, subject)} been`;
  }
  const [base] = g.verbs.find((v) => v[0] === verb);
  return `${does} ${base}`;
}

function statementText(g, who, modalKeys, past, neg, verb) {
  const [subject, , person] = who;
  const third = person === '3s';
  const modal = g.modals.find((m) => m[1] === modalKeys) ?? null; // [name, keys, pres, past, negPres, negPast]
  if (modal && past && modal[3] === null) return null;
  if (subject === 'there' && verb && !['be', 'have been'].includes(verb)) return null;
  if (modal) {
    const aux = neg ? (past ? modal[5] : modal[4]) : (past ? modal[3] : modal[2]);
    return [subject, aux, ...(verb ? [verb] : [])].join(' ');
  }
  if (!verb) {
    if (subject === 'there') return null;
    const d = past ? 'did' : third ? 'does' : 'do';
    return `${subject} ${neg ? `${d}n't` : d}`;
  }
  if (verb === 'be') return `${subject} ${beForm(person, past, neg)}`;
  if (verb === 'have' || verb === 'have been') {
    const h = past ? 'had' : third ? 'has' : 'have';
    return `${subject} ${neg ? `${h}n't` : h}${verb === 'have been' ? ' been' : ''}`;
  }
  const [base, s3, ed] = g.verbs.find((v) => v[0] === verb);
  if (neg) return `${subject} ${past ? "didn't" : third ? "doesn't" : "don't"} ${base}`;
  return `${subject} ${past ? ed : third ? s3 : base}`;
}

const FINGERS = {
  'S-': ['L', 'pinky'], 'T-': ['L', 'ring'], 'K-': ['L', 'ring'], 'P-': ['L', 'middle'], 'W-': ['L', 'middle'],
  'H-': ['L', 'index'], 'R-': ['L', 'index'],
  '-F': ['R', 'index'], '-R': ['R', 'index'], '*': ['R', 'index'], '-P': ['R', 'middle'], '-B': ['R', 'middle'],
  '-L': ['R', 'ring'], '-G': ['R', 'ring'], '-T': ['R', 'pinky'], '-S': ['R', 'pinky'], '-D': ['R', 'pinky'], '-Z': ['R', 'pinky'],
};

/** Whether a statement's keys leave an index or middle finger free to press the number bar (`#`): a question whose
 *  bar needs a ring or a pinky is not in the dictionary. Mirrors `comfortable` in src/phrases/grammar.rs. */
export function barComfortable(keys) {
  const busy = new Set([...keys].filter((k) => FINGERS[k]).map((k) => FINGERS[k].join(' ')));
  return ['index', 'middle'].some((f) => !busy.has(`L ${f}`) || !busy.has(`R ${f}`));
}

/** The composer block. */
export function grammarComposer() {
  const box = el('div', { class: 'try gcomp' }, el('div', { class: 'try__title' }, 'Build a stroke'));
  grammar().then((g) => {
    const aux = auxChoices(g);
    const verbs = [[null, 'no verb'], ...g.special.map(([v, c]) => [v, `${v}  ${c}`]), ...g.verbs.map(([v, , , c]) => [v, `${v}  ${c}`])];
    const sel = (label, options, value) => {
      const s = el('select', { 'aria-label': label }, options.map(([v, t], i) => el('option', { value: i }, t)));
      s.value = String(value);
      return [s, options];
    };
    const [whoS] = sel('starter', g.starters.map(([w, c]) => [w, `${w}  ${c}`]), 4);
    const [auxS] = sel('auxiliary', aux.map((a, i) => [i, a[2]]), 1);
    const [verbS] = sel('verb', verbs, 1);
    const notB = el('input', { type: 'checkbox', id: 'gc-not' });
    const askB = el('input', { type: 'checkbox', id: 'gc-ask' });
    const out = el('div', { class: 'gcomp__out', 'aria-live': 'polite' });
    const boardHost = el('div');
    const board = createBoard(boardHost, { compact: true });
    const lab = (t, n) => el('label', { class: 'gcomp__pick' }, el('span', {}, t), n);
    box.append(
      el('div', { class: 'gcomp__row' }, lab('Starter', whoS), lab('Auxiliary', auxS), lab('Verb', verbS),
        el('label', { class: 'gcomp__pick gcomp__not' }, notB, el('span', {}, ' not (*)')),
        el('label', { class: 'gcomp__pick gcomp__not' }, askB, el('span', {}, ` question (${g.question})`))),
      out, el('div', { class: 'boardbox__scroll' }, boardHost),
      el('p', { class: 'boardbox__hint' }, 'The board shows the keys; nothing on it is clickable. Every stroke the composer makes is a dictionary entry.'));
    const run = () => {
      const who = g.starters[Number(whoS.value)];
      const [keys, past] = aux[Number(auxS.value)];
      const verb = verbs[Number(verbS.value)][0];
      const text = phraseText(g, who, keys, past, notB.checked, verb, askB.checked);
      const stroke = text ? (g.entries[text] ?? g.merged[text] ?? null) : null;
      const awkward = text && askB.checked && !stroke && phraseText(g, who, keys, past, notB.checked, verb, false);
      out.replaceChildren(...(stroke ? [...chip(`${text}|${stroke}`)] : [el('span', { class: 'word' },
        awkward ? `no question stroke for "${text}": the number bar would need a ring or pinky finger` : 'the grammar writes nothing here')]));
      const parsed = stroke ? parseBarStroke(stroke) : null;
      if (parsed) board.show(parsed); else board.clear();
    };
    for (const n of [whoS, auxS, verbS, notB, askB]) n.addEventListener('change', run);
    run();
  });
  return box;
}
