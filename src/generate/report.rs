//! `build`: generate the dictionary, write it out, and report what it costs to type.

use super::{Briefs, Entry, Generated, Origin, Setup, cheapest, generate, keys, shortest};
use crate::num::ToF64;
use crate::output::Written;
use crate::stroke::{Stroke, parse_outline, render_outline};
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

/// The frequency bands the report breaks keys down by: the rank a band runs up to, and its name.
const BANDS: [(usize, &str); 8] = [
    (100, "top 100"),
    (1_000, "100-1k"),
    (5_000, "1k-5k"),
    (10_000, "5k-10k"),
    (20_000, "10k-20k"),
    (50_000, "20k-50k"),
    (100_000, "50k-100k"),
    (usize::MAX, "100k+"),
];

/// A dictionary to compare with besides Plover and Lapwing: its name and its outline per word.
type Against = (String, HashMap<String, String>);

/// Build the dictionary, write it as one file per role into the folder `out` (see
/// [`crate::output`]), and say what was written. Quiet by default: the files, and one warning line
/// only when something is wrong. With `report`, the whole diagnostic dump as well: pass counts,
/// what it costs to type next to Plover and Lapwing, and the star and extra-key lists. The health
/// conditions themselves are guarded by the `quality` and `report` tests, not by eyeballing this.
pub fn build(setup: &Setup, briefs: &Briefs, common: usize, out: &Path, against: Option<&Against>, report: bool, raw: bool) -> Result<()> {
    let generated = generate(setup, briefs, common)?;
    std::fs::create_dir_all(out).with_context(|| out.display().to_string())?;
    // Whatever `deploy` cached here no longer describes the folder
    let _ = std::fs::remove_file(out.join(crate::study::BUILD_KEY));
    // What the person's own entries did, for `deploy`'s report (see `pins`)
    let report_path = out.join(super::pins::REPORT_FILE);
    if generated.pins.is_empty() {
        let _ = std::fs::remove_file(&report_path);
    } else {
        std::fs::write(&report_path, serde_json::to_string_pretty(&generated.pins)?).with_context(|| report_path.display().to_string())?;
        if !generated.pins.conflicts.is_empty() {
            println!("warning: {} of your entries need a decision (`lyk deploy` lists them):", generated.pins.conflicts.len());
            for conflict in &generated.pins.conflicts {
                println!("  {conflict}");
            }
        }
    }
    let lexicon = crate::rules::solve::Lexicon { pron: &setup.pron, rank: &setup.rank, spellings: &setup.spellings, bigrams: &setup.web_bigrams, common };
    let names = crate::names::collect(setup);
    let size = crate::rules::solve::write_plugin(&setup.rules, &lexicon, &generated.entries, &names, out)?;
    println!(
        "  {:<24} the solver plugin, with its {:.1} MB lexicon in {}",
        crate::rules::solve::plugin::SOURCE_FILE,
        crate::num::ToF64::to_f64(size) / 1e6,
        crate::rules::solve::plugin::BLOB_FILE
    );
    let lane = crate::names::generate(setup, &generated.entries, &names)?;
    println!("  {:<24} the name lane: {}", crate::names::FILE, crate::names::summary(&lane, &names, setup));
    // A vowel-key outline with no recorded split (a stressed first vowel, a rest pressed together
    // or with no vowel) says nothing about how the table groups keys: measured, it would change
    // how other words' keys are written. See `site/reference/vowel-key.json`.
    let measured_entry = |e: &&crate::generate::Entry| {
        e.outline.first().is_none_or(|s| s.0 & Stroke::WEAK == 0) || generated.splits.contains_key(&render_outline(&e.outline))
    };
    let entries: Vec<(String, Vec<Stroke>)> =
        generated.entries.iter().filter(measured_entry).map(|e| (e.word.clone(), e.outline.clone())).collect();
    // Every deployed outline but the backups is attributed to its word's sounds with the solver's
    // chord tables (the model just packed), as well as those written syllable by syllable
    let blob = std::fs::read(out.join(crate::rules::solve::plugin::BLOB_FILE))?;
    let model = crate::rules::solve::Model::load(&blob).context("loading the solver model just packed")?;
    let others: Vec<(String, Vec<Stroke>)> = generated
        .entries
        .iter()
        .filter(|e| e.origin != crate::generate::Origin::Backup)
        .filter(measured_entry)
        .map(|e| (e.word.clone(), e.outline.clone()))
        .collect();
    let measured = crate::notation::measure(&setup.rules, &setup.pron, &entries, Some((&model, &others)), &generated.splits);
    let path = out.join(crate::notation::FILE);
    std::fs::write(&path, measured.notation.to_json()).with_context(|| path.display().to_string())?;
    // The dictionary keys, the name lane's too, in the short notation: each known split, else the
    // table's reading (raw with `--raw`)
    let files = if raw {
        crate::names::write(&lane, out)?;
        crate::output::write_dictionary(&generated, out)?
    } else {
        let reader = measured.notation.reader();
        let spell = |strokes: &[Stroke]| measured.notation.key_with(&reader, strokes);
        crate::names::write_spelled(&lane, out, &spell)?;
        crate::output::write_dictionary_spelled(&generated, out, &spell)?
    };
    print_files(&generated, &files, out);
    let (spelled, total) = check_keys(&generated, &measured.notation, raw)?;
    println!(
        "  {:<24} the short notation: {} symbols, {} vowel marks; {spelled} of {total} keys spelled short ({} known splits written their own way, {} as the table reads them; every other outline as the table reads its keys)",
        crate::notation::FILE,
        measured.notation.left.len() + measured.notation.right.len(),
        measured.notation.middle.len(),
        measured.notation.outlines.len(),
        measured.notation.agree.len()
    );
    if report {
        print!("{}", crate::notation::report(&measured));
        let briefs: Vec<&crate::generate::Entry> =
            generated.entries.iter().filter(|e| e.origin == crate::generate::Origin::Brief).collect();
        let listed = briefs.iter().filter(|e| measured.notation.known(&render_outline(&e.outline))).count();
        println!("  briefs: {listed} of {} with a known split (their keys attributed to their word's sounds one way only); the rest as the table reads their keys", briefs.len());
    }
    let weak = &generated.weak;
    println!(
        "  the vowel key `ə`: {} words' own outline ({} family members following their stem), {} beside their own, {} left out as collisions{}",
        weak.main,
        weak.family,
        weak.alternate,
        weak.collisions.len(),
        if weak.collisions.is_empty() || report { String::new() } else { " (build --report lists them)".to_owned() }
    );
    if report {
        for (word, outline, holder) in &weak.collisions {
            println!("    {word}: {outline} is {holder}'s");
        }
    }
    if !generated.stranded.is_empty() {
        println!(
            "warning: {} words are stranded on a worse outline than their own plain reading: {} (build --report for the rest)",
            generated.stranded.len(),
            generated.stranded.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
        );
    }
    if !report {
        return Ok(());
    }
    print_summary(setup, &generated);
    let (total, bands, worse) = tally(setup, &generated, against);
    print_costs(&total, &bands, against.map(|(name, _)| name.as_str()));
    print_lost(setup, &generated);
    print_worse(setup, &generated, worse);
    Ok(())
}

/// Every key the dictionary files were written with read back as its own outline, raw notation
/// first as every reader reads a key, and no two keys read back as the same outline: a key that
/// would read as another outline would be another entry. Returns how many keys are spelled short,
/// of how many.
fn check_keys(generated: &Generated, notation: &crate::notation::Notation, raw: bool) -> Result<(usize, usize)> {
    let (mut spelled, mut total) = (0, 0);
    let reader = notation.reader();
    let mut seen: HashSet<Vec<Stroke>> = HashSet::with_capacity(generated.entries.len());
    for entry in &generated.entries {
        let outline = if entry.origin == crate::generate::Origin::Suffix {
            let Some(hard) = crate::output::hard_suffix(&entry.outline) else { continue };
            hard
        } else {
            entry.outline.clone()
        };
        let key = if raw { render_outline(&outline) } else { notation.key_with(&reader, &outline) };
        let back: Option<Vec<Stroke>> = key.split('/').map(|part| notation.parse_stroke_with(&reader, part)).collect();
        anyhow::ensure!(back.as_ref() == Some(&outline), "the key {key:?} for {:?} reads back as {back:?}", entry.word);
        total += 1;
        if key != render_outline(&outline) && !raw {
            spelled += 1;
        }
        anyhow::ensure!(seen.insert(outline), "two entries have the key {key:?}");
    }
    Ok((spelled, total))
}

/// What was written: the total and one line per file, with unchanged ones marked.
fn print_files(generated: &Generated, files: &[Written], out: &Path) {
    println!("{}", crate::version::version_line());
    println!("wrote {} entries to {} ({} files)", generated.entries.len(), out.display(), files.len());
    for file in files {
        let unchanged = if file.changed { "" } else { "  (unchanged)" };
        let unshipped = if file.role == crate::output::Role::Backups { "  (not deployed: the solver's test set)" } else { "" };
        println!("  {:<24} {:>7} entries{unchanged}{unshipped}", file.role.file_name(), file.entries);
    }
}

/// How each pass went (`build --report`).
fn print_summary(setup: &Setup, generated: &Generated) {
    let mut by_origin: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &generated.entries {
        *by_origin.entry(format!("{:?}", entry.origin)).or_default() += 1;
    }
    println!();
    for (origin, n) in &by_origin {
        println!("  {origin:<12} {n:>7}");
    }
    println!("  words the rules could not place: {}", generated.unresolved.len());
    println!("  backup entries skipped as collisions: {}", generated.backup_skipped);
    println!("  words still contested after fixed-point peeling (the real solver's own input): {}", generated.contested);
    println!(
        "  phrase entries added: {} ({} took the stroke from a rarer word)",
        generated.phrases_added, generated.phrases_displaced
    );
    let grammar = &generated.grammar;
    println!(
        "  phrasing grammar: {} phrases placed (before any word settled), {} left out",
        grammar.added,
        grammar.unplaced.len()
    );
    println!("    verb codes: {}", grammar.codes.iter().map(|(v, c)| format!("{v} {c}")).collect::<Vec<_>>().join(", "));
    for (stroke, text, why) in &grammar.unplaced {
        println!("    left out: {text} ({}): {why}", crate::notation::shorten(stroke));
    }
    let questions = &generated.questions;
    println!(
        "  grammar questions (the number bar down): {} placed after the merged pairs, {} kept as the entry they already are, {} left out as awkward (`*` with `F`/`R`), {} left out otherwise",
        questions.added,
        questions.kept.len(),
        questions.awkward.len(),
        questions.unplaced.len()
    );
    for (text, outline) in &questions.kept {
        println!("    kept: {text} ({})", crate::notation::shorten(outline));
    }
    for (stroke, text, why) in &questions.unplaced {
        println!("    left out: {text} ({}): {why}", crate::notation::shorten(stroke));
    }
    println!("  extra single-stroke entries added last, in strokes nobody else needed: {}", generated.extras_added);
    println!("  phrase entries skipped as collisions: {}", generated.phrases_skipped);
    println!("  words stranded on a worse outline than their own, unclaimed plain reading: {}", generated.stranded.len());
    if !generated.stranded.is_empty() {
        println!("    {}", generated.stranded.join(", "));
    }
    let sample: Vec<String> =
        generated.unresolved.iter().take(40).map(|w| format!("{w} ({})", setup.pron.get(w.as_str()).map_or_else(String::new, |p| p[0].join(" ")))).collect();
    println!("    the commonest: {}", sample.join(", "));
}

/// Strokes and keys per word, each weighted by how often the word is said.
#[derive(Default)]
struct Total {
    weight: f64,
    ours: (f64, f64),
    plover: (f64, f64),
    lapwing: (f64, f64),
    other: (f64, f64),
    /// This dictionary's ergonomic cost (`ergonomics::weighted_outline`) per word
    comfort: f64,
}

/// One frequency band: weighted keys per dictionary, then the band's words counted once and how
/// many of them are one stroke here, in Plover and in Lapwing.
#[derive(Default)]
struct Band {
    weight: f64,
    keys: [f64; 4],
    words: f64,
    one_stroke: [f64; 3],
}

/// A word that costs more keys here than in Plover: the weighted excess, the word, its keys here
/// and in Plover.
type Worse<'a> = (f64, &'a str, u32, u32);

/// Every word every dictionary writes, tallied overall and by band, and the words that cost more
/// keys than Plover's.
fn tally<'a>(setup: &Setup, generated: &'a Generated, against: Option<&Against>) -> (Total, [Band; BANDS.len()], Vec<Worse<'a>>) {
    let cost_of = |outlines: Option<&Vec<String>>| {
        let outline = shortest(outlines?)?;
        Some((outline.len(), keys(&outline)))
    };
    let other_cost = |word: &str| {
        let outline = parse_outline(against?.1.get(word)?)?;
        Some((outline.len(), keys(&outline)))
    };
    let mut total = Total::default();
    let mut bands: [Band; BANDS.len()] = Default::default();
    let mut worse = Vec::new();
    for (word, outline) in cheapest(&generated.entries) {
        let (strokes, key_count) = (outline.len(), keys(outline));
        let (Some(plover), Some(lapwing)) = (cost_of(setup.gold.plover.get(word)), cost_of(setup.gold.lapwing.get(word)))
        else {
            continue;
        };
        let other = other_cost(word);
        if against.is_some() && other.is_none() {
            continue;
        }
        let other = other.unwrap_or_default();
        let weight = setup.count.get(word).copied().unwrap_or(0).to_f64();
        let add = |sum: &mut (f64, f64), (s, k): (usize, u32)| {
            sum.0 = f64::mul_add(weight, s.to_f64(), sum.0);
            sum.1 = f64::mul_add(weight, f64::from(k), sum.1);
        };
        total.weight += weight;
        add(&mut total.ours, (strokes, key_count));
        total.comfort = f64::mul_add(weight, f64::from(crate::ergonomics::weighted_outline(outline)), total.comfort);
        add(&mut total.plover, plover);
        add(&mut total.lapwing, lapwing);
        add(&mut total.other, other);
        let rank = setup.rank.get(word).copied().unwrap_or(usize::MAX);
        let band = &mut bands[BANDS.iter().position(|(to, _)| rank < *to).unwrap_or(0)];
        band.weight += weight;
        for (sum, k) in band.keys.iter_mut().zip([key_count, plover.1, lapwing.1, other.1]) {
            *sum = f64::mul_add(weight, f64::from(k), *sum);
        }
        band.words += 1.0;
        for (count, s) in band.one_stroke.iter_mut().zip([strokes, plover.0, lapwing.0]) {
            *count += f64::from(u8::from(s == 1));
        }
        if key_count > plover.1 {
            worse.push((weight * f64::from(key_count - plover.1), word, key_count, plover.1));
        }
    }
    (total, bands, worse)
}

fn print_costs(total: &Total, bands: &[Band], other: Option<&str>) {
    let other_name = other.unwrap_or("");
    println!("\nwhat a word costs on average, weighted by how often it is said");
    println!("(words all the dictionaries write; strokes and keys pressed per word)");
    println!("            strokes     keys");
    let mut rows = vec![("this", total.ours), ("plover", total.plover), ("lapwing", total.lapwing)];
    if other.is_some() {
        rows.push((other_name, total.other));
    }
    for (name, (strokes, key_count)) in rows {
        println!("  {name:<9} {:>7.3} {:>8.3}", strokes / total.weight, key_count / total.weight);
    }
    println!("  comfort cost per word (ergonomics, lower is easier): {:.3}", total.comfort / total.weight);
    println!("\nkeys per word by how common the word is, and the share of all words said;");
    println!("then, counting each word once, how many of the band's words are one stroke");
    println!("            share     this   plover  lapwing  {other_name:<8}   words  1-stroke  plover  lapwing");
    for ((_, name), band) in BANDS.iter().zip(bands).filter(|(_, band)| band.weight != 0.0) {
        let per = |k: f64| k / band.weight;
        let other = if other.is_some() { format!("  {:>7.3}", per(band.keys[3])) } else { String::from("         ") };
        let share = |n: f64| 100.0 * n / band.words;
        println!(
            "  {name:<9} {:>5.1}%  {:>7.3}  {:>7.3}  {:>7.3}{other}  {:>6}  {:>6.1}%  {:>5.1}%  {:>5.1}%",
            100.0 * band.weight / total.weight,
            per(band.keys[0]),
            per(band.keys[1]),
            per(band.keys[2]),
            band.words,
            share(band.one_stroke[0]),
            share(band.one_stroke[1]),
            share(band.one_stroke[2]),
        );
    }
}

/// The outline a star-ladder step was taken from: the step's star taken back off its stroke
/// (steps 1 and 2) or its marker strokes dropped (steps 3 and 4).
fn unladdered(outline: &[Stroke], step: u8) -> Vec<Stroke> {
    let mut wanted = outline.to_vec();
    let unstar = |s: &mut Stroke| *s = Stroke(s.0 & !Stroke::STAR);
    match step {
        1 => wanted.first_mut().into_iter().for_each(unstar),
        2 => wanted.last_mut().into_iter().for_each(unstar),
        _ => {
            while wanted.last().is_some_and(|s| s.is_marker()) {
                wanted.pop();
            }
        }
    }
    wanted
}

/// The commonest words on a star-ladder step because another word (a sound-alike, or a brief)
/// holds the outline the step was taken from, and who holds it.
fn print_lost(setup: &Setup, generated: &Generated) {
    println!("\nthe commonest words on a star because another word holds their outline");
    let holders: HashMap<String, &str> =
        generated.entries.iter().map(|e| (render_outline(&e.outline), e.word.as_str())).collect();
    let mut lost: Vec<(&Entry, String, &str)> = generated
        .entries
        .iter()
        .filter_map(|e| {
            let Origin::Ladder(step) = e.origin else { return None };
            let wanted = render_outline(&unladdered(&e.outline, step));
            let holder = holders.get(&wanted).copied().filter(|h| *h != e.word)?;
            Some((e, wanted, holder))
        })
        .collect();
    lost.sort_by_key(|(e, _, _)| setup.rank.get(&e.word).copied().unwrap_or(usize::MAX));
    for (entry, wanted, holder) in lost.iter().take(30) {
        let wanted = crate::notation::shorten(wanted);
        println!("  {:<12} {:<18} ({wanted} is {holder})", entry.word, crate::notation::outline(&entry.outline));
    }
}

/// The words that cost the most extra keys over Plover, weighted by how often they are said.
fn print_worse(setup: &Setup, generated: &Generated, mut worse: Vec<Worse>) {
    worse.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\nthe words that cost the most extra keys over plover");
    let best = cheapest(&generated.entries);
    for (_, word, ours_keys, plover_keys) in worse.iter().take(40) {
        let outline = best.get(word).map_or_else(String::new, |o| crate::notation::outline(o));
        let plover = setup.gold.plover.get(*word).and_then(|o| o.first()).map_or("", String::as_str);
        println!("  {word:<12} {ours_keys} vs {plover_keys} keys   ours {outline:<24} plover {plover}");
    }
}

/// The health conditions `build --report` used to leave to the eye, asserted on the real build and
/// silent unless one fails. Each skips with a message when the `data` folder is missing.
#[cfg(test)]
mod tests {
    use super::{Total, tally};
    use crate::dictionary_fixture;
    use std::path::Path;

    fn have_data() -> bool {
        let ok = Path::new("data").exists();
        if !ok {
            eprintln!("skipped: no data folder (run `cargo run --release -- fetch`)");
        }
        ok
    }

    /// Measured 2026-11-08: 410 unplaced (name-like and interjection words). A rise means the rules
    /// or briefs started losing words; lower the ceiling when it falls.
    const UNRESOLVED_MAX: usize = 450;
    /// Measured 2026-11-08: 16,566 contested after peeling.
    const CONTESTED_MAX: usize = 19_500;

    /// A rare word does not hold a one-stroke outline that a far commoner word has as its own
    /// extra: `ease` has `AOEZ` (its plain reading), the junk `ees` does not.
    #[test]
    fn a_rare_word_does_not_hold_a_stroke_a_common_word_keeps_for_its_extras() {
        if !have_data() {
            return;
        }
        let entries = &dictionary_fixture::generated().entries;
        let holder = |text: &str| {
            entries.iter().find(|e| crate::stroke::render_outline(&e.outline) == text).map(|e| e.word.as_str())
        };
        assert_eq!(holder("AOEZ"), Some("ease"), "AOEZ should write ease");
        assert!(
            entries.iter().filter(|e| e.word == "ees").all(|e| e.outline.len() > 1 || crate::stroke::render_outline(&e.outline) != "AOEZ"),
            "ees holds AOEZ"
        );
    }

    /// Words with no prose use take only star outlines; ordinary interjections stay plain.
    #[test]
    fn a_word_with_no_prose_use_has_only_star_outlines_and_yeah_stays_plain() {
        if !have_data() {
            return;
        }
        let setup = dictionary_fixture::setup();
        for word in ["ees", "ugh", "hmm", "shh"] {
            assert!(crate::prose::no_prose_use(setup, word), "{word} should have no prose use");
        }
        for word in ["ease", "yeah", "yea", "oh", "ah", "ok", "okay", "mr"] {
            assert!(!crate::prose::no_prose_use(setup, word), "{word} should be plain");
        }
        let entries = &dictionary_fixture::generated().entries;
        let plain = |word: &str| {
            entries.iter().any(|e| {
                e.word == word
                    && matches!(e.origin, super::Origin::Rules | super::Origin::Brief | super::Origin::Spelling | super::Origin::Family)
            })
        };
        assert!(!plain("ees") && !plain("ugh"), "a no-prose word holds a plain primary");
    }

    #[test]
    fn no_word_is_stranded_on_a_worse_outline() {
        if !have_data() {
            return;
        }
        let stranded = &dictionary_fixture::generated().stranded;
        assert!(stranded.is_empty(), "{} stranded words: {stranded:?}", stranded.len());
    }

    #[test]
    fn words_the_rules_could_not_place_stay_under_the_recorded_ceiling() {
        if !have_data() {
            return;
        }
        let n = dictionary_fixture::generated().unresolved.len();
        assert!(n <= UNRESOLVED_MAX, "{n} unplaced words, ceiling {UNRESOLVED_MAX} (measured 410)");
    }

    #[test]
    fn the_contested_count_after_peeling_is_bounded_and_nonempty() {
        if !have_data() {
            return;
        }
        let n = dictionary_fixture::generated().contested;
        assert!(n > 0 && n <= CONTESTED_MAX, "{n} contested after peeling, want 1..={CONTESTED_MAX} (measured 19101)");
    }

    #[test]
    fn phrase_and_extra_passes_each_add_entries() {
        if !have_data() {
            return;
        }
        let g = dictionary_fixture::generated();
        assert!(g.phrases_added > 0, "the phrase pass added nothing");
        assert!(g.extras_added > 0, "the extras pass added nothing");
    }

    /// The headline cost numbers: measured 3.272 keys and 1.009 strokes per word against Plover's
    /// 3.721 and 1.040; keys 3.338 once the generator took the typist's own entries
    /// (`rules/added.json`: *right* `RĪT`, *try* `TRĪ`, *read* `RAED`, see `docs/decisions.md`). Allow 2% drift upward before failing; being cheaper than Plover on both is
    /// the hard floor.
    #[test]
    fn what_a_word_costs_has_not_regressed() {
        if !have_data() {
            return;
        }
        let (setup, generated) = (dictionary_fixture::setup(), dictionary_fixture::generated());
        let (total, _, _): (Total, _, _) = tally(setup, generated, None);
        let (keys, strokes) = (total.ours.1 / total.weight, total.ours.0 / total.weight);
        let (plover_keys, plover_strokes) = (total.plover.1 / total.weight, total.plover.0 / total.weight);
        assert!(keys <= 3.338 * 1.02, "keys per word rose to {keys:.3} (measured 3.338)");
        assert!(strokes <= 1.009 * 1.02, "strokes per word rose to {strokes:.3} (measured 1.009)");
        assert!(keys < plover_keys && strokes < plover_strokes, "no longer cheaper than Plover");
    }

    /// `score --check-readme` as a test: README's tables match what `score` computes (default
    /// `--common 20000`). Rebuilds a 20k dictionary, so it is slow: run it with
    /// `cargo test --release readme_tables -- --ignored`.
    #[test]
    #[ignore = "slow: cargo test --release readme_tables -- --ignored"]
    fn readme_tables_match_score() {
        if !have_data() {
            return;
        }
        let setup = crate::analysis::Setup::load(Path::new("data"), None, Some(20_000)).expect("setup");
        let briefs = super::Briefs::built_in().expect("briefs");
        crate::analysis::check_readme(&setup, &briefs, 20_000, Path::new("README.md"), false).expect("README tables stale");
    }
}
