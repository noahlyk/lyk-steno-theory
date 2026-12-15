//! What each `lyk-steno-theory` subcommand does beyond calling one library function: deploying,
//! looking words up, family reports, and the ergonomics query. `main` only parses
//! the command line and dispatches here.

use crate::answer::{Ask, Lookup};
use crate::interactive::{self, Session};
use crate::view::{View, terminal_colour};
use crate::deploy::{Item, Source, Validate};
use crate::{analysis, built, ergonomics, family, generate, output, stroke};
use anyhow::{Context, Result};
use std::fmt::Write as _;
use std::io::BufRead;
use std::path::{Path, PathBuf};

/// Every file lyk's keymux config is made of, besides the two this binary generates fresh each
/// time (the words dictionary): the reserved stroke tables this repo
/// already tracks as its own source of truth (`rules/reserved/`), verbatim, under the numbered
/// name keymux loads them by, plus the one piece of generic keymux scaffolding (the theory-name
/// marker) every theory folder needs to be recognized and reloadable at all. Static, not derived
/// from the rules, so `deploy` can rebuild the whole folder from nothing rather than silently
/// dropping anything it doesn't happen to find already there.
///
/// `rules/reserved/modifier-chords.py` and its `regenerate.py` tool are deliberately left out of
/// this list: keymux only ever reads the `.json` a `.py` dictionary already has to be converted
/// to, and never runs the `.py` itself (see keymux's own `setup::LAPWING_FILES` comment — a `.py`
/// "needs Plover's plugin runtime, so it isn't used here"). They stay in `rules/reserved/` as this
/// repo's own source and dev tool for hand-editing that one file, not as something to ship into a
/// live config: run `python3 rules/reserved/regenerate.py` there and commit the result if that
/// file ever changes.
const STATIC_FILES: &[(&str, &str)] = &[
    ("01-lyk-commands.json", include_str!("../rules/reserved/commands.json")),
    ("03-lyk-punctuation.json", include_str!("../rules/reserved/punctuation.json")),
    ("04-lyk-emilys-modifiers.json", include_str!("../rules/reserved/emilys-modifiers.json")),
    // A keymux mod (needs keymux's `send_early`): hold `+` across strokes
    ("06-lyk-sticky-plus.rs", include_str!("../rules/reserved/sticky-plus.rs")),
    // A keymux mod (needs keymux's `outline_continues`): a `+` stroke always continues the
    // outline `PHRO*PBT` / `PHRO*EPBT` shows
    ("07-lyk-outline-join.rs", include_str!("../rules/reserved/outline-join.rs")),
    (".keymux-theory", "lyk\n"),
];

/// What decides a deploy's build besides the code: the word count, a briefs or rules file given,
/// and the data folder.
pub struct Inputs<'a> {
    pub common: usize,
    pub briefs: Option<&'a Path>,
    pub rules: Option<&'a Path>,
    pub data: &'a Path,
}

/// `deploy` (with `install`) and `study` (without): rebuild around the person's entries when
/// anything that decides the build changed (`crate::study::build_key`), print what changed
/// against the last deploy, then install every reserved stroke table and the generic
/// scaffolding keymux needs, straight into keymux's live config: the whole folder from one
/// command, not a partial update that assumes the rest is already sitting there correctly.
pub fn deploy(setup: &analysis::Setup, inputs: &Inputs, to: &Path, install: Option<(Validate, crate::deploy::Select)>) -> Result<()> {
    let to = expand_home(to)?;
    let words_out = crate::paths::built_dir();
    let mut briefs = generate::Briefs::from_path(inputs.briefs)?;
    briefs.pins = generate::pins::Pins::current(&words_out)?;
    // keymux's private dictionary beside the lyk folder: its outlines are reserved, never written
    if let Some(user) = to.parent().map(|p| p.join("00-user.json")) {
        briefs.pins.add_private(&user)?;
    }
    let key = crate::study::build_key(&briefs.pins, inputs.common, &[inputs.briefs, inputs.rules], inputs.data);
    let started = std::time::Instant::now();
    let cached = crate::study::cached(&words_out, &key);
    if cached {
        println!("build: unchanged since the last build ({}), reused", words_out.display());
    } else {
        generate::build(setup, &briefs, inputs.common, &words_out, None, false, false)?;
        crate::study::mark(&words_out, &key)?;
        println!("build: {:.0} s", started.elapsed().as_secs_f64());
    }
    let out_dir = crate::paths::out_dir();
    let before = crate::study::Snapshot::before(&out_dir, &to, setup, inputs.data);
    // The same build as the last deploy: nothing to study
    let study = if cached && before.as_ref().is_some_and(|b| b.key == key) {
        println!("no change since the last deploy");
        None
    } else {
        let study = crate::study::study(setup, &words_out, &key, &briefs.pins, before.as_ref(), &crate::study::drilled(), inputs.data)?;
        print!("{}", study.text);
        for line in &study.failing {
            println!("warning: a quote corpus bar would fail: {line}");
        }
        if !study.lost.is_empty() {
            println!("warning: {} of your entries do not type in the build (they still type live, from 00-lyk-added.json)", study.lost.len());
        }
        Some(study)
    };
    let Some((validate, select)) = install else { return Ok(()) };

    // Every generated file. The backups are not shipped: the solver plugin reads any outline that
    // sounds like a word as that word, so keymux holds no list of them (`out/lyk` keeps them, as
    // the solver's test set and the lookup commands' catalogue of ways in).
    let mut names: Vec<String> = output::Role::ALL
        .into_iter()
        .filter(|r| *r != output::Role::Backups)
        .map(|role| role.file_name().to_owned())
        .collect();
    // The solver plugin: keymux compiles the source, which reads the blob beside it
    names.extend([crate::rules::solve::plugin::BLOB_FILE, crate::rules::solve::plugin::SOURCE_FILE].map(str::to_owned));
    // The name lane: `#/` then a name's outline, lyk's own and the few borrowed from Lapwing
    names.extend([crate::names::FILE, crate::names::BORROWED_FILE].map(str::to_owned));
    // The short notation keymux writes strokes in (hidden: never read as a dictionary)
    names.push(crate::notation::FILE.to_owned());
    let generated = names.len();
    let mut items: Vec<Item> =
        names.into_iter().map(|name| Item { source: Source::File(words_out.join(&name)), name }).collect();
    items.extend(STATIC_FILES.iter().map(|(name, content)| Item { name: (*name).to_owned(), source: Source::Text(content) }));

    // The entries added on the fly (`lyk add`), from the repository as it is now, not as built
    if let Some(path) = generate::pins::added_path()
        && path.is_file()
    {
        items.push(Item { name: crate::add::LIVE_FILE.to_owned(), source: Source::File(path) });
    }

    // After the swap: remove what an earlier layout left behind. The shipped backups, any other
    // generated file no role writes now, and the two files an earlier `deploy` shipped by mistake
    // (see `STATIC_FILES`'s own comment on why they never belonged in a live config).
    let cleanup = |dir: &Path| -> Result<()> {
        let shipped_backups = dir.join(output::Role::Backups.file_name());
        if shipped_backups.exists() {
            std::fs::remove_file(&shipped_backups).with_context(|| shipped_backups.display().to_string())?;
        }
        output::remove_stale(dir)?;
        output::remove_dropped_plugin(dir);
        for stale in ["04-lyk-emilys-modifiers.py", "regenerate.py"] {
            let path = dir.join(stale);
            if path.exists() {
                std::fs::remove_file(&path).with_context(|| path.display().to_string())?;
            }
        }
        Ok(())
    };
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let env = crate::deploy::Env {
        path_var: &path_var,
        probe: &crate::deploy::pacman_has,
        typeladder_dir: crate::deploy::typeladder_config_dir_from_env(),
    };
    crate::deploy::run(
        select,
        &env,
        || {
            crate::deploy::install(&items, &to, validate, &path_var, &cleanup)?;
            println!("deployed to {} ({generated} generated, {} static)", to.display(), STATIC_FILES.len());
            Ok(())
        },
        |config_dir| {
            // Read with the build's own notation file: this process may have read an older one
            let entries = built::load_with(&words_out, built::notation_of(&words_out).as_ref())?;
            let codes = crate::deploy::codes(&entries);
            crate::deploy::export_codes(config_dir, &codes)?;
            Ok(codes.len())
        },
    )?;
    if let Some(study) = study {
        study.after.save(&out_dir)?;
    }
    println!("deploy: {:.0} s in all", started.elapsed().as_secs_f64());
    Ok(())
}

/// `deploy --rollback`: put back the files the last deploy replaced.
pub fn deploy_rollback(to: &Path, select: crate::deploy::Select) -> Result<()> {
    let to = expand_home(to)?;
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let env = crate::deploy::Env {
        path_var: &path_var,
        probe: &crate::deploy::pacman_has,
        typeladder_dir: crate::deploy::typeladder_config_dir_from_env(),
    };
    crate::deploy::run_rollback(select, &env, || crate::deploy::rollback(&to))
}

/// A leading `~/` or bare `~`, expanded against `$HOME`; any other path is returned as-is.
pub fn expand_home(path: &Path) -> Result<PathBuf> {
    let Ok(rest) = path.strip_prefix("~") else {
        return Ok(path.to_path_buf());
    };
    let home = std::env::var("HOME").context("$HOME is not set, and the path starts with ~")?;
    Ok(PathBuf::from(home).join(rest))
}

/// The solver `build` wrote beside the dictionary, if there is one: the one [`read_solver_early`]
/// started reading, when it did.
fn built_solver() -> Option<crate::rules::solve::Model> {
    let early = SOLVER_READ.lock().ok().and_then(|mut early| early.take());
    early.and_then(|reading| reading.join().ok()).unwrap_or_else(read_solver)
}

fn read_solver() -> Option<crate::rules::solve::Model> {
    let blob = std::fs::read(built_dir().join(crate::rules::solve::plugin::BLOB_FILE)).ok()?;
    crate::rules::solve::Model::load(&blob)
}

static SOLVER_READ: std::sync::Mutex<Option<std::thread::JoinHandle<Option<crate::rules::solve::Model>>>> =
    std::sync::Mutex::new(None);

/// Start reading the solver on its own thread while the rest of a lookup loads, so the first miss
/// finds it read (a tenth of a second) rather than waiting for it.
fn read_solver_early() {
    if let Ok(mut early) = SOLVER_READ.lock() {
        *early = Some(std::thread::spawn(read_solver));
    }
}

/// Where `build` writes the dictionary, and so where the query commands read it back from.
pub fn built_dir() -> PathBuf {
    crate::paths::built_dir()
}

/// Every entry of lyk's dictionary. Read back from what `build` already wrote to [`BUILT_DIR`]
/// (milliseconds) unless `rebuild` is set or nothing is built yet, then generated from scratch
/// (tens of seconds): the answers are the same, so a query never needs the slow path just to know
/// a word's outline. A dim note on stderr (terminal only) says when the files came from other code or rules (`crate::version`).
pub fn dictionary_entries(
    setup: &analysis::Setup,
    briefs_path: Option<&Path>,
    common: usize,
    rebuild: bool,
) -> Result<Vec<generate::Entry>> {
    let dir = built_dir();
    let dir = dir.as_path();
    if !rebuild && built::exists(dir) {
        if let Some(note) = crate::version::stale_note(dir) {
            eprintln!("{note}");
        }
        return built::load(dir);
    }
    let briefs = generate::Briefs::from_path(briefs_path)?;
    Ok(generate::generate(setup, &briefs, common)?.entries)
}

/// The backups the lookup lists as further ways to type a word, when the dictionary is read
/// back from `out/lyk` (a rebuilt one already has them all as entries).
fn read_back_backups(rebuild: bool) -> Option<built::Backups> {
    let dir = built_dir();
    let dir = dir.as_path();
    (!rebuild && built::exists(dir)).then(|| built::Backups::load(dir).ok()).flatten()
}

/// What `lookup`, `keys`, `resolve` and `stroke` take besides the query.
#[derive(Debug, Clone, Copy, Default)]
pub struct LookupOptions {
    /// Show the physical keys that press each stroke
    pub show_keys: bool,
    /// Only the best outline of each word
    pub fast: bool,
    /// Every outline of each word, not the first [`OTHER_OUTLINES`] others
    pub all: bool,
    /// The query is stroke notation whatever its case (`resolve`, `stroke`)
    pub stroke_mode: bool,
}

/// How many of a word's other outlines `lookup` prints without `--all`.
pub const OTHER_OUTLINES: usize = 6;

/// The one lookup, forward or backward, for `lookup`, `keys`, `resolve` and `stroke`: keymux's
/// `steno lookup`, with all three theories.
///
/// With a query, print its answer. With none, open the interactive session: type, and the
/// answer follows. Without a terminal that reads one query per line from standard input
/// instead. See [`crate::answer`] for what the answer holds and [`crate::interactive`] for the
/// keys.
///
/// `sources` is the data folder and `--rules`: with a dictionary built and no `--rebuild`, what
/// the lookup reads comes from its cache (`crate::lookup_cache`), made again whenever a file it was
/// made from changes, so a lookup takes milliseconds rather than seconds.
pub fn run_lookup(
    setup: &impl Fn(Option<usize>) -> Result<analysis::Setup>,
    sources: (&Path, Option<&Path>),
    query: Option<&str>,
    options: LookupOptions,
    common: usize,
    briefs_path: Option<&Path>,
    rebuild: bool,
) -> Result<()> {
    if let Some(query) = query
        && query.trim().is_empty()
    {
        println!("Nothing to look up");
        return Ok(());
    }
    let dir = built_dir();
    let dir = dir.as_path();
    let crate::lookup_cache::Loaded { setup, entries, backups, cheapest } = if !rebuild && built::exists(dir) {
        read_solver_early();
        if let Some(note) = crate::version::stale_note(dir) {
            eprintln!("{note}");
        }
        crate::lookup_cache::load(sources.0, sources.1, common, dir, &crate::paths::cache_dir())?
    } else {
        let setup = setup(Some(common))?;
        let entries = dictionary_entries(&setup, briefs_path, common, rebuild)?;
        crate::lookup_cache::Loaded { setup, entries, backups: read_back_backups(rebuild), cheapest: None }
    };
    let lookup =
        Lookup::with_cheapest(&setup, &entries, backups.as_ref(), cheapest.as_deref()).with_solver(built_solver);
    let session = Session::new(options.show_keys, options.fast, options.stroke_mode);
    match query {
        Some(query) => {
            let ask = Ask { fast: options.fast, stroke_mode: options.stroke_mode, extra: 8 };
            let answer = lookup.answer(query, ask);
            let (answer, hidden) = if options.all { (answer, 0) } else { answer.capped(OTHER_OUTLINES) };
            let color = terminal_colour();
            for line in (View { show_keys: options.show_keys, color }).lines(&answer) {
                println!("{line}");
            }
            if hidden > 0 {
                println!("{}", crate::view::dim(&format!("+{hidden} more: lyk lookup --all"), color));
            }
            if answer.rows.is_empty() && answer.problem.is_none() {
                println!("No stroke for \"{}\"", query.trim());
            }
        }
        None if interactive::is_interactive() => {
            interactive::run(&lookup, session)?;
        }
        None => interactive::run_lines(&lookup, &session, &mut std::io::stdin().lock(), &mut std::io::stdout().lock())?,
    }
    // Freeing a few million strings takes longer than the lookup did, and the process is ending
    std::mem::forget(lookup);
    std::mem::forget((setup, entries, backups, cheapest));
    Ok(())
}

/// The stream a `resolve` argument holds, if it is more than one outline: strokes written one
/// after another (a pasted sentence), split on spaces or lines.
#[must_use]
pub fn stroke_stream(outline: &[String]) -> Option<String> {
    let text = outline.join(" ");
    (text.split_whitespace().nth(1).is_some()).then_some(text)
}

/// `resolve` of a stroke stream: the text it types. The reading is keymux's (`steno read`), so it
/// is the deployed dictionary, solver, joins and undo, exactly as if struck.
pub fn run_read_stream(stream: &str) -> Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let keymux = crate::deploy::find_on_path("keymux", &path_var)
        .context("reading a stroke stream needs keymux on PATH (it types the strokes)")?;
    let mut child = Command::new(keymux)
        .args(["steno", "read"])
        .stdin(Stdio::piped())
        .spawn()
        .context("running keymux steno read")?;
    child.stdin.take().context("keymux's stdin")?.write_all(stream.as_bytes())?;
    let status = child.wait()?;
    anyhow::ensure!(status.success(), "keymux steno read failed ({status}); a keymux without `steno read` needs updating");
    Ok(())
}

/// The text `translate` was given: the arguments, else the files (`-` is stdin), else stdin when
/// it is not a terminal.
fn translate_input(text: &[String], files: &[PathBuf]) -> Result<String> {
    use std::io::{IsTerminal, Read};
    if !text.is_empty() {
        return Ok(text.join(" "));
    }
    let read_stdin = || -> Result<String> {
        let mut all = String::new();
        std::io::stdin().read_to_string(&mut all).context("reading stdin")?;
        Ok(all)
    };
    if files.is_empty() {
        if std::io::stdin().is_terminal() {
            anyhow::bail!("nothing to translate: give the text, `-f FILE`, or pipe it in");
        }
        return read_stdin();
    }
    let mut all = Vec::new();
    for file in files {
        all.push(if file.as_os_str() == "-" { read_stdin()? } else { std::fs::read_to_string(file).with_context(|| file.display().to_string())? });
    }
    // Each file is its own paragraph at least
    Ok(all.join("\n\n"))
}

/// `translate`: English text to strokes in a theory (see [`crate::translate`]).
pub fn run_translate(
    sources: (&Path, Option<&Path>),
    text: &[String],
    files: &[PathBuf],
    theories: &[String],
    mode: crate::translate::Mode,
    common: usize,
    spell: bool,
) -> Result<()> {
    use crate::translate::{self as tr, Mode};
    let mut notes = Vec::new();
    if theories.iter().any(|t| t == "?" || t == "list") {
        let names: Vec<String> = tr::named_theories(sources.0).into_iter().map(|(n, _)| n).collect();
        println!("{}", names.join(", "));
        return Ok(());
    }
    let source = tr::resolve(theories, sources.0, &mut notes)?;
    for note in &notes {
        eprintln!("{note}");
    }
    let input = translate_input(text, files)?;
    let (name, paragraphs) = match source {
        tr::Source::Lyk => {
            let dir = built_dir();
            if !built::exists(&dir) {
                anyhow::bail!("no lyk dictionary at {}: run `lyk build` first", dir.display());
            }
            read_solver_early();
            if let Some(note) = crate::version::stale_note(&dir) {
                eprintln!("{note}");
            }
            let loaded = crate::lookup_cache::load(sources.0, sources.1, common, &dir, &crate::paths::cache_dir())?;
            let lookup = Lookup::with_cheapest(&loaded.setup, &loaded.entries, loaded.backups.as_ref(), loaded.cheapest.as_deref())
                .with_solver(built_solver);
            let paragraphs = tr::translate(&tr::Lyk::new(&lookup, spell), &input);
            // Freeing a few million strings takes longer than the translation did
            std::mem::forget(lookup);
            std::mem::forget(loaded);
            ("lyk".to_owned(), paragraphs)
        }
        tr::Source::Files { label, dictionary, is_plover } => {
            let own = tr::Plain::from_dictionary(&dictionary);
            let plain = if is_plover {
                own
            } else {
                // Marks and the capitalize stroke it lacks are Plover's (and marked so), and with
                // `--spell` the letters
                let tr::Source::Files { dictionary: plover, .. } = tr::resolve(&["plover".to_owned()], sources.0, &mut Vec::new())? else {
                    unreachable!("plover is files")
                };
                own.with_fallback(tr::Plain::from_dictionary(&plover))
            };
            (label, tr::translate(&plain.spelling(spell), &input))
        }
    };
    match mode {
        Mode::Strokes => print!("{}", tr::strokes_text(&paragraphs)),
        Mode::Tsv => print!("{}", tr::tsv_text(&paragraphs)),
        Mode::Pretty => {
            let width = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).filter(|w| *w >= 20).unwrap_or(100);
            print!("{}", tr::pretty_text(&paragraphs, width));
            eprint!("{}", tr::Summary::of(&paragraphs).text(&name));
        }
    }
    Ok(())
}

/// The interactive form of the commands that explain more than a lookup (`explain`,
/// `ergonomics`, `paths`, `family`): the same session and answer as `lookup`, and Enter leaves
/// the answer on screen and runs `report` for the line. Piped, `report` runs for each line read.
fn run_report_session(lookup: &Lookup<'_>, name: &'static str, report: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
    let session = Session { enter: name, ..Session::new(false, false, false) };
    if interactive::is_interactive() {
        if let Some(query) = interactive::run(lookup, session)?
            && !query.trim().is_empty()
        {
            report(query.trim())?;
        }
        return Ok(());
    }
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            break;
        }
        report(line.trim())?;
        println!();
    }
    Ok(())
}

/// `explain`: how the rules write a word, step by step. With no word, the interactive session,
/// which runs this on Enter.
pub fn run_explain(
    setup: &impl Fn(Option<usize>) -> Result<analysis::Setup>,
    word: Option<&str>,
    common: usize,
    briefs_path: Option<&Path>,
    rebuild: bool,
) -> Result<()> {
    let setup = setup(Some(common))?;
    let entries = dictionary_entries(&setup, briefs_path, common, rebuild)?;
    let backups = read_back_backups(rebuild);
    let lookup = Lookup::new(&setup, &entries, backups.as_ref()).with_solver(built_solver);
    let dictionary = lookup.dictionary();
    if let Some(word) = word {
        analysis::explain(&setup, dictionary, word);
        return Ok(());
    }
    run_report_session(&lookup, "explain", &mut |word| {
        analysis::explain(&setup, dictionary, word);
        Ok(())
    })
}

/// `ergonomics`: a stroke outline is scored directly, with no dictionary needed - the fast path
/// for just trying a chord shape. A word is looked up against the built dictionary's own chosen
/// outline first, the same lookup `lookup`/`resolve` use, so what's explained is the real,
/// deployed stroke for that word, not a guess at one. With no query, the interactive session,
/// which runs this on Enter.
pub fn run_ergonomics(
    setup: &impl Fn(Option<usize>) -> Result<analysis::Setup>,
    query: Option<&str>,
    common: usize,
    briefs_path: Option<&Path>,
    rebuild: bool,
) -> Result<()> {
    if let Some(query) = query
        && let Some(strokes) = crate::notation::parse_outline(query)
    {
        report_ergonomics(&strokes, query, false);
        return Ok(());
    }
    let setup = setup(Some(common))?;
    let entries = dictionary_entries(&setup, briefs_path, common, rebuild)?;
    let backups = read_back_backups(rebuild);
    let lookup = Lookup::new(&setup, &entries, backups.as_ref()).with_solver(built_solver);
    let report = |query: &str| {
        if let Some(strokes) = crate::notation::parse_outline(query) {
            report_ergonomics(&strokes, query, false);
        } else if let Some(outline) = lookup.dictionary().get(query) {
            report_ergonomics(outline, query, true);
        } else {
            println!("{query:?} is not a stroke outline and not a word in the built dictionary");
        }
    };
    if let Some(query) = query {
        report(query);
        return Ok(());
    }
    run_report_session(&lookup, "ergonomics", &mut |query| {
        report(query);
        Ok(())
    })
}

fn report_ergonomics(strokes: &[stroke::Stroke], query: &str, is_word: bool) {
    if is_word {
        let (short, raw) = (crate::notation::outline(strokes), stroke::render_outline(strokes));
        let keys = if short == raw { String::new() } else { format!(" (keys {raw})") };
        println!("{query}  ->  {short}{keys}:");
    } else {
        println!("{query} (a stroke outline):");
    }
    println!("{}", ergonomics::explain_outline(strokes));
}

/// `paths`: every way the lattice writes a word, and what became of each. With no word, the
/// interactive session, which runs this on Enter (generating the dictionary the first time,
/// since the lattice is not in the built files).
pub fn run_paths(
    setup: &impl Fn(Option<usize>) -> Result<analysis::Setup>,
    word: Option<&str>,
    limit: usize,
    common: usize,
    briefs_path: Option<&Path>,
    rebuild: bool,
) -> Result<()> {
    let setup = setup(Some(common))?;
    let briefs = generate::Briefs::from_path(briefs_path)?;
    if let Some(word) = word {
        let generated = generate::generate(&setup, &briefs, common)?;
        generate::print_paths(&setup, &generated, word, limit);
        return Ok(());
    }
    let entries = dictionary_entries(&setup, briefs_path, common, rebuild)?;
    let backups = read_back_backups(rebuild);
    let lookup = Lookup::new(&setup, &entries, backups.as_ref()).with_solver(built_solver);
    let mut generated: Option<generate::Generated> = None;
    run_report_session(&lookup, "paths", &mut |word| {
        if generated.is_none() {
            eprintln!("generating the dictionary for the lattice (tens of seconds, once) ...");
            generated = Some(generate::generate(&setup, &briefs, common)?);
        }
        if let Some(generated) = &generated {
            generate::print_paths(&setup, generated, &word.to_lowercase(), limit);
        }
        Ok(())
    })
}

/// `family`: one word's family, the whole dictionary's family report (`report`), or with
/// neither the interactive session, which runs a word's family on Enter (generating the
/// dictionary the first time, since the family links are not in the built files).
pub fn run_family(
    setup: &impl Fn(Option<usize>) -> Result<analysis::Setup>,
    word: Option<&str>,
    report: bool,
    common: usize,
    briefs_path: Option<&Path>,
    rebuild: bool,
) -> Result<()> {
    let setup = setup(Some(common))?;
    let briefs = generate::Briefs::from_path(briefs_path)?;
    if word.is_some() || report {
        let generated = generate::generate(&setup, &briefs, common)?;
        match word {
            Some(word) => print_family(&setup, &generated, word),
            None => print!("{}", family_report(&setup, &generated, 25)),
        }
        return Ok(());
    }
    let entries = dictionary_entries(&setup, briefs_path, common, rebuild)?;
    let backups = read_back_backups(rebuild);
    let lookup = Lookup::new(&setup, &entries, backups.as_ref()).with_solver(built_solver);
    let mut generated: Option<generate::Generated> = None;
    run_report_session(&lookup, "family", &mut |word| {
        if generated.is_none() {
            eprintln!("generating the dictionary for the family links (tens of seconds, once) ...");
            generated = Some(generate::generate(&setup, &briefs, common)?);
        }
        if let Some(generated) = &generated {
            print_family(&setup, generated, &word.to_lowercase());
        }
        Ok(())
    })
}

/// Every member of `word`'s family, root first, then by frequency: see `Command::Family`.
pub fn print_family(setup: &analysis::Setup, generated: &generate::Generated, word: &str) {
    let links = &generated.links;
    let root = family::root(links, word);
    let cheapest = generate::cheapest(&generated.entries);
    let index = generate::index(generated);
    let mut members: Vec<&str> = links
        .keys()
        .map(String::as_str)
        .filter(|w| family::root(links, w) == root)
        .collect();
    members.sort_by_key(|w| (setup.rank.get(*w).copied().unwrap_or(usize::MAX), *w));
    members.insert(0, root);
    println!("family of {root:?}: {} member(s)", members.len());
    for member in members {
        let own = cheapest.get(member).map_or_else(|| "-".to_owned(), |o| stroke::render_outline(o));
        let Some(link) = links.get(member) else {
            println!("  {member:<18} {:<22} (root)", crate::notation::shorten(&own));
            continue;
        };
        let stem_outline = cheapest.get(link.stem.as_str());
        let backup = stem_outline.map(|s| {
            let mut composed = s.to_vec();
            composed.extend_from_slice(&link.strokes);
            setup.rules.joined(&mut composed);
            stroke::render_outline(&composed)
        });
        let short = crate::notation::shorten;
        let backup_note = match &backup {
            Some(text) if index.get(text) == Some(&member) => format!("backup {}", short(text)),
            Some(text) => index
                .get(text)
                .map_or_else(|| format!("backup {} not built", short(text)), |other| format!("backup {} lost to {other:?}", short(text))),
            None => "stem has no outline".to_owned(),
        };
        let starts = if family::follows_family(links, &cheapest, member) { "follows the family" } else { "own shape" };
        println!(
            "  {member:<18} {:<22} = {} + -{:<5} {backup_note}  [{starts}]",
            short(&own),
            link.stem,
            link.suffix
        );
    }
    let mut prefixed: Vec<(&String, &family::PrefixLink)> = generated
        .prefix_links
        .iter()
        .filter(|(_, link)| family::root(links, &link.stem) == root)
        .collect();
    prefixed.sort_by_key(|(w, _)| (setup.rank.get(*w).copied().unwrap_or(usize::MAX), w.as_str()));
    for (member, link) in prefixed {
        let own = cheapest.get(member.as_str()).map_or_else(|| "-".to_owned(), |o| stroke::render_outline(o));
        let shape = cheapest
            .get(link.stem.as_str())
            .and_then(|stem| family::prefixed(link, stem, &cheapest))
            .map(|o| stroke::render_outline(&o));
        let note = if shape.as_deref() == Some(own.as_str()) { "follows the family" } else { "own shape" };
        println!(
            "  {member:<18} {:<22} = {}- + {:<11} prefix shape {}  [{note}]",
            crate::notation::shorten(&own),
            link.prefix,
            link.stem,
            shape.map_or_else(|| "-".to_owned(), |s| crate::notation::shorten(&s))
        );
    }
}

/// The whole dictionary's family numbers for the top `TOP` words, and the commonest members whose
/// own outline doesn't start from their stem's: printed by `family` with no word and by `build`.
pub fn family_report(setup: &analysis::Setup, generated: &generate::Generated, show: usize) -> String {
    const TOP: usize = 10_000;
    let cheapest = generate::cheapest(&generated.entries);
    let index = generate::index(generated);
    let mut by_suffix: std::collections::BTreeMap<&str, [usize; 3]> = std::collections::BTreeMap::new();
    let mut odd: Vec<(usize, &str, String, &str, String)> = Vec::new();
    for (word, link) in &generated.links {
        let rank = setup.rank.get(word).copied().unwrap_or(usize::MAX);
        if rank >= TOP {
            continue;
        }
        let (Some(stem), Some(own)) = (cheapest.get(link.stem.as_str()), cheapest.get(word.as_str())) else {
            continue;
        };
        let tally = by_suffix.entry(link.suffix).or_default();
        tally[0] += 1;
        let mut composed = stem.to_vec();
        composed.extend_from_slice(&link.strokes);
        setup.rules.joined(&mut composed);
        if index.get(&stroke::render_outline(&composed)) == Some(&word.as_str()) {
            tally[1] += 1;
        }
        if family::follows_family(&generated.links, &cheapest, word) {
            tally[2] += 1;
        } else {
            odd.push((rank, word, stroke::render_outline(own), link.stem.as_str(), stroke::render_outline(stem)));
        }
    }
    let mut out = format!(
        "word families in the top {TOP}: members by ending, how many can be typed as stem + ending, \
         and how many have an outline that follows the family's shape\n"
    );
    let pct = |part: usize, whole: usize| part * 100 / whole.max(1);
    for (suffix, [n, backup, starts]) in &by_suffix {
        let _ = writeln!(
            out,
            "  -{suffix:<6} {n:>5} members   stem + ending {backup:>5} ({:>3}%)   follows family {starts:>5} ({:>3}%)",
            pct(*backup, *n),
            pct(*starts, *n),
        );
    }
    odd.sort();
    out += "the commonest members whose outline doesn't follow the family\n";
    for (rank, word, own, stem, stem_outline) in odd.into_iter().take(show) {
        let (own, stem_outline) = (crate::notation::shorten(&own), crate::notation::shorten(&stem_outline));
        let _ = writeln!(out, "  #{rank:<6} {word:<16} {own:<14} stem {stem} {stem_outline}");
    }
    out
}

/// The sticky-plus mod `deploy` ships, read as ordinary Rust: what it answers keymux.
#[cfg(test)]
#[path = "../rules/reserved/sticky-plus.rs"]
mod sticky_plus;

#[cfg(test)]
mod sticky_plus_tests {
    use super::sticky_plus::send_early;
    use crate::stroke::Stroke;

    fn bits(outline: &str) -> i64 {
        i64::from(Stroke::parse(outline).expect("a stroke").0)
    }

    #[test]
    fn a_stroke_goes_when_only_plus_is_still_down() {
        let plus = i64::from(Stroke::JOIN);
        assert_eq!(plus, 1 << 23, "the mod's own bit for + is the join key's");
        let kat = bits("KAT") | plus;
        assert_eq!(send_early(plus, kat), 1, "+ held alone, the stroke goes");
        assert_eq!(send_early(bits("-T") | plus, kat), 0, "a key of the stroke still down: wait");
        assert_eq!(send_early(plus, plus), 0, "+ by itself is no stroke");
        assert_eq!(send_early(bits("KA"), bits("KAT")), 0, "without + nothing changes");
    }
}

/// The outline-join mod `deploy` ships, read as ordinary Rust: what it answers keymux.
#[cfg(test)]
#[path = "../rules/reserved/outline-join.rs"]
mod outline_join;

#[cfg(test)]
mod outline_join_tests {
    use super::outline_join::outline_continues;
    use crate::stroke::Stroke;

    fn bits(outline: &str) -> i64 {
        i64::from(Stroke::parse(outline).expect("a stroke").0)
    }

    #[test]
    fn a_plus_stroke_continues_the_outline_shown() {
        let plus = i64::from(Stroke::JOIN);
        assert_eq!(plus, 1 << 23, "the mod's own bit for + is the join key's");
        assert_eq!(outline_continues(bits("+STKPWAEUGS")), 1);
        assert_eq!(outline_continues(plus), 1, "+ alone too");
        assert_eq!(outline_continues(bits("TPHAT")), 0, "without + it is the engine's call");
    }

    #[test]
    fn deploy_ships_it_after_the_sticky_plus() {
        let names: Vec<&str> = super::STATIC_FILES.iter().map(|(name, _)| *name).collect();
        let sticky = names.iter().position(|n| *n == "06-lyk-sticky-plus.rs").expect("sticky plus ships");
        let join = names.iter().position(|n| *n == "07-lyk-outline-join.rs").expect("outline join ships");
        assert!(sticky < join);
        let (_, text) = super::STATIC_FILES[join];
        assert!(text.contains("extern \"C\" fn outline_continues"), "the export keymux asks for");
    }
}

#[cfg(test)]
mod typable_tests {
    #[test]
    fn only_more_than_one_outline_is_a_stream() {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(super::stroke_stream(&args(&["KAT/TKOG"])), None);
        assert_eq!(super::stroke_stream(&args(&[" KAT "])), None);
        assert_eq!(super::stroke_stream(&args(&[])), None);
        assert_eq!(super::stroke_stream(&args(&["KAT", "TKOG"])), Some("KAT TKOG".to_owned()));
        assert_eq!(super::stroke_stream(&args(&["KAT\n\nTKOG"])), Some("KAT\n\nTKOG".to_owned()));
    }

    use crate::stroke::Stroke;

    /// Every stroke of every dictionary file `build` writes and `deploy` ships can be pressed: no
    /// right-pinky diagonal pair or triple (`site/reference/typable.json`) anywhere.
    #[test]
    fn every_stroke_of_every_emitted_dictionary_is_typable() {
        let dir = crate::test_dir::TestDir::new("lyk-typable");
        let setup = crate::dictionary_fixture::setup();
        let generated = crate::dictionary_fixture::generated();
        crate::output::write_dictionary(generated, &dir).expect("the dictionary writes");
        let names = crate::names::collect(setup);
        let lane = crate::names::generate(setup, &generated.entries, &names).expect("the lane generates");
        crate::names::write(&lane, &dir).expect("the lane writes");
        let mut files: Vec<(String, String)> = std::fs::read_dir(&*dir)
            .expect("the folder reads")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).expect("the file reads")))
            .collect();
        files.extend(super::STATIC_FILES.iter().filter(|(name, _)| std::path::Path::new(name).extension().is_some_and(|x| x == "json")).map(|(name, text)| ((*name).to_owned(), (*text).to_owned())));
        assert!(files.len() > 6, "{:?}", files.iter().map(|(n, _)| n).collect::<Vec<_>>());
        let mut bad = Vec::new();
        for (name, text) in &files {
            let table: std::collections::BTreeMap<String, String> = serde_json::from_str(text).expect("a dictionary");
            for outline in table.keys() {
                for stroke in outline.split('/') {
                    match Stroke::parse(stroke) {
                        Some(s) if s.typable() => {}
                        Some(_) => bad.push(format!("{name}: {outline}")),
                        None => bad.push(format!("{name}: {outline} (does not parse)")),
                    }
                }
            }
        }
        assert!(bad.is_empty(), "untypable strokes: {bad:#?}");
    }
}

/// `inventbrief`: the cheapest outlines for `text` that the built dictionary leaves free (see
/// [`generate::invent`]), and the line that adds the best one to `rules/briefs.toml`.
pub fn run_invent_brief(setup: &mut analysis::Setup, entries: &[generate::Entry], text: &str, sounds: Option<&str>, limit: usize, all: bool) -> Result<()> {
    use generate::invent::{Holder, invent};
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    anyhow::ensure!(!text.is_empty(), "give the output to invent a brief for: `lyk inventbrief <output>`");
    let one_word = !text.contains(' ');
    let sounds: Option<Vec<String>> = sounds.map(|s| s.split_whitespace().map(str::to_uppercase).collect());
    if sounds.is_some() && !one_word {
        anyhow::bail!("--sounds is for one word; a phrase is written from its words' own outlines");
    }
    let lower = text.to_lowercase();
    let had_pron = setup.pron.contains_key(&lower);
    let reserved = generate::reserved_outlines()?;
    let found = invent(setup, entries, &reserved, &text, sounds.clone());
    let shown = crate::notation::shown();
    let now = generate::cheapest(entries).get(lower.as_str()).map(|o| shown.outline(o));
    match (&now, one_word, had_pron, &sounds) {
        (Some(now), ..) => println!("{text:?} is {now} now"),
        (None, true, false, None) => println!("{text:?} has no pronunciation on record: written by its spelling (`--sounds \"L IH1 K\"` sounds it out)"),
        (None, ..) => println!("{text:?} has no entry now"),
    }
    let free = |h: &Holder| !matches!(h, Holder::Taken(_));
    // The best one-stroke options, then the best of two strokes or more (half as many, at least 3)
    let shown_ok = |c: &&generate::invent::Invented| all || free(&c.holder);
    let listed: Vec<_> = found
        .iter()
        .filter(shown_ok)
        .filter(|c| c.outline.len() == 1)
        .take(limit)
        .chain(found.iter().filter(shown_ok).filter(|c| c.outline.len() > 1).take(limit.div_ceil(2).max(3)))
        .collect();
    if listed.is_empty() {
        println!("no outline found{}", if all { "" } else { " free (--all lists the taken ones)" });
        return Ok(());
    }
    let width = listed.iter().map(|c| c.spelled.chars().count()).max().unwrap_or(0);
    for c in &listed {
        let holder = match &c.holder {
            Holder::Free => "free".to_owned(),
            Holder::Spare(w) => format!("free (a spare of {w:?})"),
            Holder::Taken(w) => format!("taken by {w:?}"),
        };
        let strokes = c.outline.len();
        let keys = generate::keys(&c.outline);
        let outline = &c.spelled;
        println!("  {outline:<width$}  {strokes} stroke{} {keys:>2} keys  {holder:<24} {}", if strokes == 1 { " " } else { "s" }, c.from);
    }
    if let Some(best) = found.iter().find(|c| free(&c.holder)) {
        let raw = stroke::render_outline(&best.outline);
        let spelled = &best.spelled;
        let key = if lower.chars().all(|c| c.is_ascii_lowercase() || c == '\'') { lower } else { format!("{lower:?}") };
        let note = if *spelled == raw { String::new() } else { format!("  # keys {raw}") };
        println!("\nrules/briefs.toml:  {key} = \"{spelled}\"{note}");
    }
    Ok(())
}

/// Outlines for `lyk add`: the generator's few best free single strokes, then its best free
/// two-stroke ones (a word with no entry often wants a split: `PIX/+EL`), as `lyk inventbrief`
/// finds them. Empty when the data is not downloaded.
pub fn add_ideas(data_dir: &Path, rules: Option<&Path>, text: &str) -> Result<Vec<crate::add::Idea>> {
    use generate::invent::{Holder, invent};
    const ONE: usize = 3;
    const TWO: usize = 6;
    if crate::paths::require_data(data_dir).is_err() {
        return Ok(Vec::new());
    }
    let mut setup = analysis::Setup::load(data_dir, rules, Some(100_000))?;
    let entries = dictionary_entries(&setup, None, 100_000, false)?;
    let reserved = generate::reserved_outlines()?;
    let found = invent(&mut setup, &entries, &reserved, text, None);
    let free = |c: &&generate::invent::Invented| !matches!(c.holder, Holder::Taken(_));
    let ones = found.iter().filter(free).filter(|c| c.outline.len() == 1).take(ONE);
    let twos = found.iter().filter(free).filter(|c| c.outline.len() == 2).take(TWO);
    Ok(ones
        .chain(twos)
        .map(|c| crate::add::Idea { outline: c.spelled.clone(), strokes: c.outline.len(), keys: generate::keys(&c.outline), from: c.from.clone() })
        .collect())
}
