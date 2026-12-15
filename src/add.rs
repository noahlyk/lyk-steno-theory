//! `lyk add`: define an entry on the fly. It works at once (written into keymux's live lyk
//! folder), is kept in the repository (`rules/added.json`, which `deploy` ships), is committed
//! there (a run of adds stays one commit) and is pushed after a quiet hour. keymux's add window
//! saves through the same code ([`save_hook`]). `--private` entries go to
//! the person's own `00-user.json` and never touch the repository.
//!
//! It reads only the deployed dictionaries and their notation table, never the build data, so it
//! answers fast and works from anywhere.

use crate::notation::{Notation, Reader};
use crate::stroke::Stroke;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, HashMap};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The entries file, relative to the repository.
pub const ENTRIES: &str = "rules/added.json";
/// The name it is deployed under: `00-`, so it ranks before every generated dictionary.
pub const LIVE_FILE: &str = "00-lyk-added.json";
/// The subject every commit of entries starts with.
const SUBJECT: &str = "feat(entries): ";
/// Longest commit subject before the list is cut.
const SUBJECT_LIMIT: usize = 72;
/// How long after the last add the commits are pushed.
const QUIET: &str = "1h";
/// The transient systemd unit that pushes.
const PUSH_UNIT: &str = "lyk-push-added";
/// Most outlines suggested.
const SUGGESTIONS: usize = 6;

type Entries = BTreeMap<String, String>;

/// What `lyk add` was asked to do.
#[derive(Debug, Default)]
pub struct Request {
    pub text: Option<String>,
    pub outline: Option<String>,
    pub private: bool,
    pub force: bool,
}

/// An outline the generator offers for a text (one stroke or two), as `lyk inventbrief` finds it.
#[derive(Debug, Clone)]
pub struct Idea {
    pub outline: String,
    pub strokes: usize,
    pub keys: u32,
    pub from: String,
}

/// The repository to record entries in: `LYK_REPO`, the current folder, or the one last used.
pub fn repository() -> Option<PathBuf> {
    if let Some(repo) = std::env::var_os("LYK_REPO").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(repo)).filter(|p| crate::paths::is_checkout(p));
    }
    let remembered = config_home()?.join("lyk/repo");
    if let Ok(here) = std::env::current_dir()
        && crate::paths::is_checkout(&here)
    {
        // Remember the first checkout only: a later run inside a worktree must not take over
        if !std::fs::read_to_string(&remembered).is_ok_and(|p| crate::paths::is_checkout(Path::new(p.trim()))) {
            let _ = write_atomic(&remembered, &format!("{}\n", here.display()));
        }
        return Some(here);
    }
    let path = std::fs::read_to_string(remembered).ok()?;
    Some(PathBuf::from(path.trim())).filter(|p| crate::paths::is_checkout(p))
}

fn home_dir(var: &str, under_home: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(under_home)))
}

fn config_home() -> Option<PathBuf> {
    home_dir("XDG_CONFIG_HOME", ".config")
}

/// The entries file in use: the repository's, else the user's data folder.
pub fn entries_path(repo: Option<&Path>) -> Result<PathBuf> {
    if let Some(repo) = repo {
        return Ok(repo.join(ENTRIES));
    }
    Ok(home_dir("XDG_DATA_HOME", ".local/share").context("no $HOME")?.join("lyk/added.json"))
}

fn read_entries(path: &Path) -> Result<Entries> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).with_context(|| format!("{} is not a JSON object of strings", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Entries::new()),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let dir = path.parent().context("a file with no folder")?;
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    let temp = dir.join(format!(".lyk-tmp-{}", path.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&temp, content).with_context(|| temp.display().to_string())?;
    std::fs::rename(&temp, path).with_context(|| path.display().to_string())
}

fn to_json(entries: &Entries) -> Result<String> {
    Ok(format!("{}\n", serde_json::to_string_pretty(entries)?))
}

/// What the deployed dictionaries hold, read with their own notation table.
pub struct Live {
    dir: PathBuf,
    notation: Notation,
    reader: Reader,
    /// Strokes to the text the first dictionary in load order gives them.
    taken: HashMap<Vec<Stroke>, String>,
    /// The outlines whose entry in `taken` is the user's own `00-user.json`'s.
    private: std::collections::HashSet<Vec<Stroke>>,
}

impl Live {
    /// Read keymux's lyk folder `dir` and the user's `00-user.json` beside it.
    pub fn load(dir: &Path) -> Result<Self> {
        let table = dir.join(crate::notation::FILE);
        let text = std::fs::read_to_string(&table)
            .with_context(|| format!("{} is missing: run `lyk deploy` first", table.display()))?;
        let mut notation = Notation::from_json(&text).with_context(|| format!("{} is not a notation file", table.display()))?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == "json")
                    && p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.'))
            })
            .collect();
        files.sort();
        let user = dir.parent().map(|parent| parent.join("00-user.json"));
        if let Some(user) = &user {
            files.insert(0, user.clone());
        }
        let texts: Vec<(&PathBuf, String)> = files.iter().filter_map(|f| Some((f, std::fs::read_to_string(f).ok()?))).collect();
        for (_, text) in &texts {
            notation.learn_keys(text);
        }
        let reader = notation.reader();
        let mut taken = HashMap::new();
        let mut private = std::collections::HashSet::new();
        for (file, text) in &texts {
            let Ok(map) = serde_json::from_str::<Entries>(text) else { continue };
            for (key, word) in map {
                let strokes: Option<Vec<Stroke>> = key.split('/').map(|p| notation.parse_stroke_with(&reader, p)).collect();
                if let Some(strokes) = strokes
                    && !taken.contains_key(&strokes)
                {
                    if Some(*file) == user.as_ref() {
                        private.insert(strokes.clone());
                    }
                    taken.insert(strokes, word);
                }
            }
        }
        Ok(Self { dir: dir.to_path_buf(), notation, reader, taken, private })
    }

    /// A typed outline, raw or alias notation, as strokes.
    pub fn parse(&self, outline: &str) -> Result<Vec<Stroke>> {
        outline
            .split('/')
            .map(|part| self.notation.parse_stroke_with(&self.reader, part.trim()))
            .collect::<Option<Vec<_>>>()
            .filter(|s| !s.is_empty())
            .with_context(|| format!("`{outline}` is not an outline"))
    }

    /// Whether the entry on `strokes` is the user's private one (`00-user.json`).
    fn is_private(&self, strokes: &[Stroke]) -> bool {
        self.private.contains(strokes)
    }

    pub fn render(&self, strokes: &[Stroke]) -> String {
        self.notation.outline_with(&self.reader, strokes)
    }

    /// The outlines that type `word`, shortest first.
    fn outlines_of(&self, word: &str) -> Vec<Vec<Stroke>> {
        let mut found: Vec<Vec<Stroke>> = self.taken.iter().filter(|(_, w)| *w == word).map(|(s, _)| s.clone()).collect();
        found.sort_by_key(|s| (s.len(), s.iter().map(|k| k.0.count_ones()).sum::<u32>(), s.clone()));
        found
    }

    /// Free outlines for `text`, made from the outlines of the word it is built on, each with
    /// where it came from.
    pub fn suggest(&self, text: &str) -> Vec<(String, String)> {
        let mut found: Vec<(Vec<Stroke>, String)> = Vec::new();
        for (base, ending) in bases(text) {
            let keys: &[&str] = match ending {
                "s" => &["-Z", "-S"],
                "ed" => &["-D"],
                "ing" => &["-G"],
                "er" => &["-R"],
                "ly" => &["-L"],
                _ => &[],
            };
            let bits: Vec<u32> = keys.iter().filter_map(|k| Stroke::parse(k)).map(|s| s.0).collect();
            for outline in self.outlines_of(&base).into_iter().take(3) {
                let Some((&last, head)) = outline.split_last() else { continue };
                let from = format!("from {base} {}", self.render(&outline));
                let mut finals = Vec::new();
                for &bit in &bits {
                    finals.push(Stroke(last.0 | bit));
                    finals.push(Stroke(last.0 | bit | Stroke::STAR));
                }
                finals.push(Stroke(last.0 | Stroke::STAR));
                let mut candidates: Vec<Vec<Stroke>> = finals.iter().map(|&f| [head, &[f]].concat()).collect();
                // The word again, then the ending: `VÔ/VÔZ`
                for &bit in &bits {
                    candidates.push([outline.as_slice(), &[Stroke(last.0 | bit)]].concat());
                }
                for candidate in candidates {
                    if candidate.iter().all(|s| s.typable())
                        && !self.taken.contains_key(&candidate)
                        && !found.iter().any(|(c, _)| *c == candidate)
                    {
                        found.push((candidate, from.clone()));
                    }
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        found.truncate(SUGGESTIONS);
        found.into_iter().map(|(strokes, from)| (self.render(&strokes), from)).collect()
    }
}

/// The words `text` may be built on, with the ending taken off.
fn bases(text: &str) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    let mut push = |stem: Option<&str>, add: &str, ending: &'static str| {
        if let Some(stem) = stem.filter(|s| s.len() > 1) {
            out.push((format!("{stem}{add}"), ending));
        }
    };
    push(text.strip_suffix("'s"), "", "s");
    push(text.strip_suffix("ies"), "y", "s");
    push(text.strip_suffix("es"), "", "s");
    push(text.strip_suffix('s'), "", "s");
    push(text.strip_suffix("ed"), "", "ed");
    push(text.strip_suffix("ed"), "e", "ed");
    push(text.strip_suffix("ing"), "", "ing");
    push(text.strip_suffix("ing"), "e", "ing");
    push(text.strip_suffix("er"), "", "er");
    push(text.strip_suffix("ly"), "", "ly");
    out.push((text.to_owned(), ""));
    out
}

/// What keymux types for an outline now, `None` when it types nothing but the strokes.
fn reads_as(live: &Live, strokes: &[Stroke]) -> Option<String> {
    let outline = live.render(strokes);
    let output = Command::new("keymux").args(["steno", "read", &outline]).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    // Untranslated strokes come back as their own notation, one word each
    let raw = live.parse(&text.split_whitespace().collect::<Vec<_>>().join("/")).is_ok_and(|s| s == strokes);
    (output.status.success() && !text.is_empty() && !raw).then_some(text)
}

/// Run git in `repo`; its trimmed output on success.
fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").arg("-C").arg(repo).args(args).output().context("could not run git")?;
    if !output.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_owned())
}

/// Why nothing may be committed or pushed in `repo` right now.
fn busy(repo: &Path) -> Option<&'static str> {
    if git(repo, &["symbolic-ref", "--short", "-q", "HEAD"]).ok().as_deref() != Some("main") {
        return Some("the checkout is not on main");
    }
    let mid_operation = ["rebase-merge", "rebase-apply", "MERGE_HEAD", "CHERRY_PICK_HEAD"].iter().any(|name| {
        git(repo, &["rev-parse", "--git-path", name]).is_ok_and(|p| repo.join(p).exists())
    });
    mid_operation.then_some("the checkout is in the middle of a rebase or merge")
}

fn only_entries(repo: &Path, commit: &str) -> bool {
    git(repo, &["diff-tree", "--no-commit-id", "--name-only", "-r", commit]).is_ok_and(|files| files == ENTRIES)
}

/// Whether the last commit is one of ours that has not been pushed, so a new entry joins it.
fn amendable(repo: &Path) -> bool {
    git(repo, &["log", "-1", "--format=%s"]).is_ok_and(|s| s.starts_with(SUBJECT))
        && only_entries(repo, "HEAD")
        && git(repo, &["merge-base", "--is-ancestor", "HEAD", "origin/main"]).is_err()
}

/// The commit subject for the change from `before` to `after`.
fn subject(before: &Entries, after: &Entries) -> String {
    let mut words: Vec<String> =
        after.iter().filter(|(k, v)| before.get(*k) != Some(*v)).map(|(k, v)| if v == DELETED { format!("unbind {k}") } else { v.clone() }).collect();
    words.extend(before.iter().filter(|(k, _)| !after.contains_key(*k)).map(|(k, v)| if v == DELETED { format!("rebind {k}") } else { format!("-{v}") }));
    words.sort();
    words.dedup();
    let mut text = SUBJECT.to_owned();
    for (n, word) in words.iter().enumerate() {
        let word = word.replace(['\n', '\r'], " ");
        let separator = if n == 0 { "" } else { ", " };
        if n > 0 && text.chars().count() + separator.len() + word.chars().count() > SUBJECT_LIMIT - 10 {
            let _ = std::fmt::Write::write_fmt(&mut text, format_args!(", +{} more", words.len() - n));
            break;
        }
        text.push_str(separator);
        text.push_str(&word);
    }
    text
}

/// Commit the entries file alone, joining the last commit when that one is an unpushed entry
/// commit. Returns what happened, in a few words.
pub fn commit(repo: &Path) -> Result<String> {
    if let Some(why) = busy(repo) {
        return Ok(format!("not committed: {why} (the next add picks it up)"));
    }
    if git(repo, &["status", "--porcelain", "--", ENTRIES])?.is_empty() {
        return Ok("nothing to commit".to_owned());
    }
    let amend = amendable(repo);
    let base = if amend { "HEAD^" } else { "HEAD" };
    let before: Entries = git(repo, &["show", &format!("{base}:{ENTRIES}")])
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let after = read_entries(&repo.join(ENTRIES))?;
    git(repo, &["add", "--", ENTRIES])?;
    if amend && git(repo, &["diff", "--cached", "--quiet", "HEAD^", "--", ENTRIES]).is_ok() {
        // The change undid the whole commit: drop it
        git(repo, &["reset", "-q", "--soft", "HEAD^"])?;
        git(repo, &["reset", "-q", "--", ENTRIES])?;
        return Ok("dropped the entry commit".to_owned());
    }
    let message = subject(&before, &after);
    let mut args = vec!["commit", "-q", "-m", &message];
    if amend {
        args.push("--amend");
    }
    args.extend(["--", ENTRIES]);
    git(repo, &args)?;
    Ok(if amend { "added to the last commit".to_owned() } else { "committed".to_owned() })
}

/// Push when the only unpushed commits are entry commits; anything else waits for a normal push.
pub fn push_now() -> Result<()> {
    let Some(repo) = repository() else { return Ok(()) };
    if let Some(why) = busy(&repo) {
        println!("not pushed: {why}");
        return Ok(());
    }
    git(&repo, &["fetch", "-q", "origin", "main"])?;
    let ahead = git(&repo, &["rev-list", "origin/main..main"])?;
    if ahead.is_empty() {
        return Ok(());
    }
    if !ahead.lines().all(|c| only_entries(&repo, c)) {
        println!("not pushed: other commits are waiting too; they go with your next push");
        return Ok(());
    }
    git(&repo, &["push", "-q", "origin", "main"])?;
    println!("pushed");
    Ok(())
}

/// A command that can reach the user's systemd: keymux's daemon runs the save hook with no
/// `XDG_RUNTIME_DIR`.
fn user_command(program: &str) -> Command {
    use std::os::unix::fs::MetadataExt;
    let mut command = Command::new(program);
    if std::env::var_os("XDG_RUNTIME_DIR").is_none()
        && let Some(uid) = std::env::var_os("HOME").and_then(|h| std::fs::metadata(h).ok()).map(|m| m.uid())
    {
        command.env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"));
    }
    command
}

/// The ssh agent's socket: this environment's, else the user session's.
fn ssh_agent() -> Option<String> {
    std::env::var("SSH_AUTH_SOCK").ok().or_else(|| {
        let output = user_command("systemctl").args(["--user", "show-environment"]).output().ok()?;
        String::from_utf8_lossy(&output.stdout).lines().find_map(|l| l.strip_prefix("SSH_AUTH_SOCK=")).map(str::to_owned)
    })
}

/// (Re)start the quiet-hour timer. `LYK_NO_PUSH=1` turns it off.
fn schedule_push(repo: &Path) -> &'static str {
    if cfg!(test) || std::env::var_os("LYK_NO_PUSH").is_some_and(|v| !v.is_empty() && v != "0") {
        return "not pushing (LYK_NO_PUSH)";
    }
    let _ = user_command("systemctl").args(["--user", "stop", &format!("{PUSH_UNIT}.timer")]).output();
    let _ = user_command("systemctl").args(["--user", "reset-failed", &format!("{PUSH_UNIT}.service")]).output();
    let Ok(exe) = std::env::current_exe() else { return "push not scheduled" };
    let mut command = user_command("systemd-run");
    command.args(["--user", "--quiet", "--collect", &format!("--unit={PUSH_UNIT}"), &format!("--on-active={QUIET}")]);
    // A failed push (no ssh key loaded, offline) tries again an hour later
    command.args(["--property=Restart=on-failure", "--property=RestartSec=3600"]);
    command.arg(format!("--setenv=LYK_REPO={}", repo.display()));
    if let Some(sock) = ssh_agent() {
        command.arg(format!("--setenv=SSH_AUTH_SOCK={sock}"));
    }
    command.arg(exe).args(["add", "--push-now"]);
    if command.output().is_ok_and(|o| o.status.success()) { "pushes after a quiet hour" } else { "push not scheduled" }
}

/// Write the entries where keymux reads them, then record them in git.
fn publish(repo: Option<&Path>, live_dir: &Path, entries: &Entries) -> Result<String> {
    write_atomic(&entries_path(repo)?, &to_json(entries)?)?;
    write_atomic(&live_dir.join(LIVE_FILE), &to_json(entries)?)?;
    let Some(repo) = repo else {
        return Ok("saved outside the repository (no checkout found: set LYK_REPO)".to_owned());
    };
    let committed = commit(repo)?;
    Ok(format!("{committed}, {}", schedule_push(repo)))
}

/// Save one entry. The caller has already settled whether `outline` may be overwritten.
fn save(live: &Live, strokes: &[Stroke], text: &str, private: bool) -> Result<String> {
    let outline = live.render(strokes);
    if private {
        let status = Command::new("keymux")
            .args(["steno", "add", &outline, text])
            .stdout(std::process::Stdio::null())
            .status()
            .context("could not run keymux")?;
        if !status.success() {
            bail!("`keymux steno add` failed");
        }
        return Ok(format!("{outline} → {text:?} (private: 00-user.json)"));
    }
    save_in(live, repository().as_deref(), strokes, text)
}

/// Save one entry in the repository `repo`.
fn save_in(live: &Live, repo: Option<&Path>, strokes: &[Stroke], text: &str) -> Result<String> {
    let outline = live.render(strokes);
    let mut entries = read_entries(&entries_path(repo)?)?;
    // One key per stroke sequence, however it was spelled before
    entries.retain(|key, _| live.parse(key).ok().as_deref() != Some(strokes));
    entries.insert(outline.clone(), text.to_owned());
    let done = publish(repo, &live.dir, &entries)?;
    Ok(format!("{outline} → {text:?} ({done})"))
}

fn ask(prompt: &str) -> Result<String> {
    print!("{prompt}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

/// `lyk add`: ask for whatever was not given, warn about what the outline types now, save.
pub fn run(request: Request, live_dir: &Path, ideas: &dyn Fn(&str) -> Vec<Idea>) -> Result<()> {
    let live = Live::load(live_dir)?;
    let interactive = std::io::stdin().is_terminal();
    let text = match request.text {
        Some(text) => text,
        None if interactive => ask("text: ")?,
        None => bail!("usage: lyk add <text> [outline]"),
    };
    if text.is_empty() {
        bail!("no text: nothing added");
    }
    let existing = live.outlines_of(&text);
    if !existing.is_empty() {
        let shown: Vec<String> = existing.iter().take(4).map(|s| live.render(s)).collect();
        println!("{text:?} is already typed by {}", shown.join(", "));
    }
    let outline = if let Some(outline) = request.outline {
        outline
    } else {
        let mut free = live.suggest(&text);
        for (n, (outline, from)) in free.iter().enumerate() {
            println!("  {}  {outline:<12} {from}", n + 1);
        }
        // What the generator would write it as: a few single strokes, then two-stroke splits
        for idea in ideas(&text) {
            let free_here = live.parse(&idea.outline).is_ok_and(|s| !live.taken.contains_key(&s));
            if free_here && !free.iter().any(|(o, _)| *o == idea.outline) {
                let n = free.len() + 1;
                let how = if idea.strokes == 1 { "1 stroke ".to_owned() } else { format!("{} strokes", idea.strokes) };
                println!("  {n}  {:<12} {how} {:>2} keys  {}", idea.outline, idea.keys, idea.from);
                free.push((idea.outline, idea.from));
            }
        }
        if !interactive {
            bail!("pick an outline: lyk add {text:?} <outline>");
        }
        let answer = ask("outline (number, or type one; empty cancels): ")?;
        match answer.parse::<usize>() {
            Ok(n) => free.get(n.wrapping_sub(1)).context("no such number")?.0.clone(),
            Err(_) if answer.is_empty() => bail!("nothing added"),
            Err(_) => answer,
        }
    };
    let strokes = live.parse(&outline)?;
    let rendered = live.render(&strokes);
    if let Some(taken) = live.taken.get(&strokes).filter(|t| **t != text) {
        println!("{rendered} types {taken:?} now");
        let others: Vec<String> =
            live.outlines_of(taken).iter().filter(|s| **s != strokes).take(4).map(|s| live.render(s)).collect();
        match others.as_slice() {
            [] => println!("{taken:?} has no other outline"),
            _ => println!("{taken:?} is also typed by {}", others.join(", ")),
        }
        let go = request.force || (interactive && ask(&format!("replace it with {text:?}? [y/N] "))?.eq_ignore_ascii_case("y"));
        if !go {
            bail!("nothing added (--force replaces it)");
        }
    } else if !live.taken.contains_key(&strokes)
        && let Some(read) = reads_as(&live, &strokes).filter(|r| *r != text)
    {
        println!("{rendered} has no entry; keymux reads it as {read:?} for now, yours will win");
    }
    println!("{}", save(&live, &strokes, &text, request.private)?);
    Ok(())
}

/// keymux's entry that deletes the same outline in every dictionary after it: an added one
/// unbinds a built-in outline.
pub const DELETED: &str = "{:deleted}";

/// What an outline types once the added entries are read, for a message: `types "x"`, or
/// `is unbound` / `has no entry`.
fn now_types(live: &Live, strokes: &[Stroke]) -> String {
    match live.taken.get(strokes) {
        Some(text) if text == DELETED => "is unbound".to_owned(),
        Some(text) => format!("types {text:?}"),
        None => "has no entry".to_owned(),
    }
}

/// Take the added entries on `strokes` out of the entries file of `repo` and keymux's copy.
/// Returns the texts they typed (none: nothing was there) and what happened in git.
fn unbind(live: &Live, repo: Option<&Path>, strokes: &[Stroke]) -> Result<(Vec<String>, String)> {
    let mut entries = read_entries(&entries_path(repo)?)?;
    let mut gone = Vec::new();
    entries.retain(|key, text| {
        let hit = live.parse(key).ok().as_deref() == Some(strokes);
        if hit {
            gone.push(text.clone());
        }
        !hit
    });
    if gone.is_empty() {
        return Ok((gone, String::new()));
    }
    Ok((gone, publish(repo, &live.dir, &entries)?))
}

/// The one line `--remove` and the add window's empty text print once `strokes` is unbound.
fn unbound_line(live_dir: &Path, strokes: &[Stroke], gone: &[String], done: &str) -> Result<String> {
    // Read again: the outline now falls through to the built-in dictionaries
    let after = Live::load(live_dir)?;
    let outline = after.render(strokes);
    let was = if gone.iter().all(|t| t == DELETED) {
        "the unbinding is undone".to_owned()
    } else {
        format!("was {:?}", gone.join(", "))
    };
    Ok(format!("removed {outline} ({was}); it {} now ({done})", now_types(&after, strokes)))
}

/// `lyk add --remove <outline>`: unbind an outline. An added entry is taken back; a built-in
/// outline (no added entry) is unbound by an added `{:deleted}` entry, after asking (or with
/// `--force`).
pub fn remove(outline: &str, force: bool, live_dir: &Path) -> Result<()> {
    let live = Live::load(live_dir)?;
    let strokes = live.parse(outline)?;
    let repo = repository();
    let (gone, done) = unbind(&live, repo.as_deref(), &strokes)?;
    if !gone.is_empty() {
        println!("{}", unbound_line(live_dir, &strokes, &gone, &done)?);
        return Ok(());
    }
    let rendered = live.render(&strokes);
    let Some(built_in) = live.taken.get(&strokes) else {
        bail!("{rendered} has no entry: nothing to unbind");
    };
    println!("{rendered} is not one of your added entries: it types {built_in:?} from the built-in dictionary");
    if live.is_private(&strokes) {
        bail!("it is a private entry: delete it from keymux's 00-user.json");
    }
    let interactive = std::io::stdin().is_terminal();
    let go = force || (interactive && ask(&format!("unbind it (an added {DELETED} entry)? [y/N] "))?.eq_ignore_ascii_case("y"));
    if !go {
        bail!("nothing changed (--force unbinds it; `lyk add <text> {rendered}` gives it another word)");
    }
    println!("{} (`lyk add --remove {rendered}` brings {built_in:?} back)", save(&live, &strokes, DELETED, false)?);
    Ok(())
}

/// `lyk add --remove-text <text>`: take back every added entry that types `text`.
pub fn remove_text(text: &str, live_dir: &Path) -> Result<()> {
    let live = Live::load(live_dir)?;
    let repo = repository();
    let entries = read_entries(&entries_path(repo.as_deref())?)?;
    let outlines: Vec<Vec<Stroke>> = entries.iter().filter(|(_, t)| *t == text).filter_map(|(k, _)| live.parse(k).ok()).collect();
    if outlines.is_empty() {
        bail!("no added entry types {text:?} (`lyk add --list`)");
    }
    for strokes in outlines {
        let (gone, done) = unbind(&Live::load(live_dir)?, repo.as_deref(), &strokes)?;
        if !gone.is_empty() {
            println!("{}", unbound_line(live_dir, &strokes, &gone, &done)?);
        }
    }
    Ok(())
}

/// `lyk add --list`.
pub fn list() -> Result<()> {
    for (outline, text) in read_entries(&entries_path(repository().as_deref())?)? {
        println!("{outline:<14} {text}");
    }
    Ok(())
}

/// The added entries a `lyk lookup` query names, by outline or by text.
pub fn matching(query: &str) -> Vec<(String, String)> {
    let Ok(entries) = entries_path(repository().as_deref()).and_then(|p| read_entries(&p)) else { return Vec::new() };
    entries.into_iter().filter(|(k, v)| k.eq_ignore_ascii_case(query) || v.eq_ignore_ascii_case(query)).collect()
}

/// keymux's `steno_add_save` hook: `KEYMUX_ADD_OUTLINE` and `KEYMUX_ADD_TEXT` in, one line out.
/// The popup has already shown what the outline types, so this overwrites. An empty text unbinds
/// the outline: its added entry is taken back (nothing else is touched). With `KEYMUX_ADD_LIST`
/// set it prints the entries it can take back, as a JSON object, for the window to know.
pub fn save_hook(live_dir: &Path) -> Result<()> {
    if std::env::var_os("KEYMUX_ADD_LIST").is_some_and(|v| !v.is_empty()) {
        print!("{}", to_json(&read_entries(&entries_path(repository().as_deref())?)?)?);
        return Ok(());
    }
    let outline = std::env::var("KEYMUX_ADD_OUTLINE").context("KEYMUX_ADD_OUTLINE is not set")?;
    let text = std::env::var("KEYMUX_ADD_TEXT").context("KEYMUX_ADD_TEXT is not set")?;
    println!("{}", hook(live_dir, repository().as_deref(), &outline, &text)?);
    Ok(())
}

/// The save hook's work, for `repo`.
fn hook(live_dir: &Path, repo: Option<&Path>, outline: &str, text: &str) -> Result<String> {
    let live = Live::load(live_dir)?;
    let strokes = live.parse(outline)?;
    if !text.is_empty() {
        return save_in(&live, repo, &strokes, text);
    }
    let (gone, done) = unbind(&live, repo, &strokes)?;
    if gone.is_empty() {
        return Ok(format!("{} is not an added entry: nothing removed", live.render(&strokes)));
    }
    unbound_line(live_dir, &strokes, &gone, &done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_git(repo: &Path, args: &[&str]) -> String {
        git(repo, args).unwrap()
    }

    fn repo(name: &str) -> crate::test_dir::TestDir {
        let dir = crate::test_dir::TestDir::new(name);
        run_git(&dir, &["init", "-q", "-b", "main"]);
        for (key, value) in [("user.name", "t"), ("user.email", "t@example.invalid"), ("commit.gpgsign", "false")] {
            run_git(&dir, &["config", key, value]);
        }
        std::fs::create_dir_all(dir.join("rules")).unwrap();
        std::fs::write(dir.join(ENTRIES), "{}\n").unwrap();
        std::fs::write(dir.join("other"), "1").unwrap();
        run_git(&dir, &["add", "."]);
        run_git(&dir, &["commit", "-q", "-m", "start"]);
        dir
    }

    fn add(repo: &Path, entries: &[(&str, &str)]) -> String {
        let map: Entries = entries.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        std::fs::write(repo.join(ENTRIES), to_json(&map).unwrap()).unwrap();
        commit(repo).unwrap()
    }

    fn log(repo: &Path) -> Vec<String> {
        run_git(repo, &["log", "--format=%s"]).lines().map(str::to_owned).collect()
    }

    #[test]
    fn adds_in_a_row_are_one_commit_and_other_work_stays_out() {
        let dir = repo("lyk-add-squash");
        std::fs::write(dir.join("other"), "2").unwrap();
        run_git(&dir, &["add", "other"]);
        add(&dir, &[("A", "one")]);
        add(&dir, &[("A", "one"), ("B", "two")]);
        assert_eq!(log(&dir), ["feat(entries): one, two", "start"]);
        assert!(only_entries(&dir, "HEAD"));
        assert_eq!(run_git(&dir, &["diff", "--cached", "--name-only"]), "other");
    }

    #[test]
    fn another_commit_or_a_push_starts_a_new_one() {
        let dir = repo("lyk-add-break");
        add(&dir, &[("A", "one")]);
        std::fs::write(dir.join("other"), "2").unwrap();
        run_git(&dir, &["commit", "-q", "-a", "-m", "work"]);
        add(&dir, &[("A", "one"), ("B", "two")]);
        assert_eq!(log(&dir), ["feat(entries): two", "work", "feat(entries): one", "start"]);
        run_git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        add(&dir, &[("A", "one"), ("B", "two"), ("C", "three")]);
        assert_eq!(log(&dir)[0], "feat(entries): three");
        assert_eq!(log(&dir).len(), 5);
    }

    #[test]
    fn taking_the_only_entry_back_drops_the_commit() {
        let dir = repo("lyk-add-undo");
        add(&dir, &[("A", "one")]);
        add(&dir, &[]);
        assert_eq!(log(&dir), ["start"]);
        assert_eq!(run_git(&dir, &["status", "--porcelain"]), "");
    }

    #[test]
    fn off_main_nothing_is_committed() {
        let dir = repo("lyk-add-branch");
        run_git(&dir, &["checkout", "-q", "-b", "side"]);
        assert!(add(&dir, &[("A", "one")]).starts_with("not committed"));
        assert_eq!(log(&dir), ["start"]);
    }

    #[test]
    fn a_long_list_is_cut() {
        let after: Entries = (0..30).map(|n| (format!("{n}"), format!("word{n:02}"))).collect();
        let subject = subject(&Entries::new(), &after);
        assert!(subject.chars().count() <= SUBJECT_LIMIT, "{subject}");
        assert!(subject.ends_with(" more"));
    }

    /// A repository with `added` entries, and keymux's lyk folder with them deployed over a
    /// built-in dictionary where `KAT` is "cat".
    fn deployed(name: &str, added: &[(&str, &str)]) -> (crate::test_dir::TestDir, PathBuf) {
        let dir = repo(name);
        let live = dir.join("keymux/lyk");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join(crate::notation::FILE), crate::notation::shown().to_json()).unwrap();
        std::fs::write(live.join("10-lyk.json"), "{\"KAT\": \"cat\"}\n").unwrap();
        add(&dir, added);
        std::fs::copy(dir.join(ENTRIES), live.join(LIVE_FILE)).unwrap();
        (dir, live)
    }

    #[test]
    fn an_empty_text_unbinds_the_added_entry_and_the_built_in_comes_back() {
        let (dir, live) = deployed("lyk-add-unbind", &[("KAT", "kitten"), ("TKOG", "dog")]);
        let said = hook(&live, Some(&dir), "KAT", "").unwrap();
        assert!(said.contains("was \"kitten\"") && said.contains("types \"cat\" now"), "{said}");
        for file in [dir.join(ENTRIES), live.join(LIVE_FILE)] {
            assert_eq!(read_entries(&file).unwrap().keys().collect::<Vec<_>>(), ["TKOG"]);
        }
        // Taking back what this run of adds added leaves one commit with the rest
        assert_eq!(log(&dir), ["feat(entries): dog", "start"]);
    }

    #[test]
    fn an_empty_text_on_an_outline_with_no_added_entry_changes_nothing() {
        let (dir, live) = deployed("lyk-add-unbind-none", &[("TKOG", "dog")]);
        let said = hook(&live, Some(&dir), "KAT", "").unwrap();
        assert!(said.contains("nothing removed"), "{said}");
        assert_eq!(read_entries(&dir.join(ENTRIES)).unwrap().len(), 1);
        assert_eq!(log(&dir), ["feat(entries): dog", "start"]);
    }

    #[test]
    fn a_built_in_outline_is_unbound_by_a_deleted_entry_and_taking_it_back_rebinds() {
        let (dir, live) = deployed("lyk-add-unbind-built-in", &[]);
        let said = hook(&live, Some(&dir), "KAT", DELETED).unwrap();
        assert!(said.contains(DELETED), "{said}");
        assert_eq!(now_types(&Live::load(&live).unwrap(), &[Stroke::parse("KAT").unwrap()]), "is unbound");
        assert_eq!(log(&dir)[0], "feat(entries): unbind KAT");
        let said = hook(&live, Some(&dir), "KAT", "").unwrap();
        assert!(said.contains("the unbinding is undone") && said.contains("types \"cat\" now"), "{said}");
    }

    #[test]
    fn endings_come_off() {
        assert!(bases("vias").contains(&("via".to_owned(), "s")));
        assert!(bases("making").contains(&("make".to_owned(), "ing")));
    }
}
