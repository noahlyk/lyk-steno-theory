//! The generated dictionary as files: several small steno JSON dictionaries, one per role, instead
//! of one big one, each key in lyk's short notation where the outline's split is known (`NĪT`) and
//! raw where it is not (`build --raw`: every key raw, as Plover reads them).
//!
//! Every entry goes to the file for the way it was made (see [`Role`]). Outlines never repeat
//! across the files (the generator keeps exactly one word per outline), so which file loads first
//! never changes what a stroke means; the split is for people and for keymux. For a person, the
//! file says what kind of outline it is: `words` is where each word's own outline lives, `backups`
//! holds the `+` fallbacks, `extras` the extra one-stroke spellings. For keymux, each file is cached
//! and reloaded on its own (see its README), so a theory change that only moves some entries
//! rewrites only some files, and a file whose content did not change is not even touched: a build
//! that changes nothing leaves every file's modification time alone.

use crate::generate::{written, Generated, Origin};
use crate::stroke::{Stroke, render_outline};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::Path;

/// The part of a dictionary a file holds. The file name carries the `02-lyk-` prefix keymux
/// orders the whole theory by (`01-` commands, `03-` punctuation, `04-` modifiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// The outlines the person typing memorized (`rules/memorized.toml`): each word's own, first
    Memorized,
    /// Where each word's own outline lives: gold briefs, the plain rules reading, spelling and
    /// voicing variants, ladder-settled clashes, and family members' shapes
    Words,
    /// Long words written shorter (the shortening steps)
    Short,
    /// The vowel key's outlines that are their word's own (they replaced a `*` dodge); the
    /// other vowel-first words' `ə` outlines are in [`Self::Alternates`]
    Weak,
    /// Another pronunciation's outline for a word, and a vowel-first word's `ə` outline beside its own
    Alternates,
    /// `+`-joined fallbacks composed from other words' own outlines
    Backups,
    /// Extra single-stroke ways to write a word, filling strokes nothing else needed
    Extras,
    /// Two common words in one stroke
    Phrases,
    /// The phrasing grammar: starter + auxiliary + verb in one stroke
    Phrasing,
    /// Standalone suffix strokes
    Suffixes,
}

impl Role {
    pub const ALL: [Self; 10] = [
        Self::Memorized,
        Self::Words,
        Self::Short,
        Self::Weak,
        Self::Alternates,
        Self::Backups,
        Self::Extras,
        Self::Phrases,
        Self::Phrasing,
        Self::Suffixes,
    ];

    /// The file this role is written to.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Memorized => "02-lyk-memorized.json",
            Self::Words => "02-lyk-words.json",
            Self::Short => "02-lyk-short.json",
            Self::Weak => "02-lyk-weak.json",
            Self::Alternates => "02-lyk-alternates.json",
            Self::Backups => "02-lyk-backups.json",
            Self::Extras => "02-lyk-extras.json",
            Self::Phrases => "02-lyk-phrases.json",
            Self::Phrasing => "02-lyk-phrasing.json",
            Self::Suffixes => "02-lyk-suffixes.json",
        }
    }

    /// Which file an entry made in this way belongs to.
    pub const fn of(origin: Origin) -> Self {
        match origin {
            Origin::Memorized => Self::Memorized,
            Origin::Preferred
            | Origin::Brief
            | Origin::Rules
            | Origin::Spelling
            | Origin::Voicing
            | Origin::Ladder(_)
            | Origin::Family => Self::Words,
            Origin::Short(_) => Self::Short,
            Origin::Weak => Self::Weak,
            Origin::Alternate | Origin::WeakAlternate => Self::Alternates,
            Origin::Backup => Self::Backups,
            Origin::Extra => Self::Extras,
            Origin::Phrase => Self::Phrases,
            Origin::Grammar => Self::Phrasing,
            Origin::Suffix => Self::Suffixes,
        }
    }
}

/// The outlines (to their words) that are a family's shape: `build` writes it beside the
/// dictionary files so a dictionary read back ranks them as the generator did.
pub const FAMILY_FILE: &str = "family.json";

/// The outlines (to their words) of the words file that are the person's preferred outlines
/// (`rules/added.json`, see `generate::pins`), for the same reason; written only when there are any.
pub const PREFERRED_FILE: &str = "preferred.json";

/// Rewritten by every `build`, even when no dictionary file changed, so its time says when the
/// dictionary was last checked; holds the version that built it and a hash of `rules/` (`crate::version`).
pub const BUILT_STAMP: &str = ".built";

/// Whether `name` is one of the files this module writes, current or from an earlier layout.
pub fn is_generated_name(name: &str) -> bool {
    name.starts_with("02-lyk-") && Path::new(name).extension().is_some_and(|ext| ext == "json")
}

/// What was written for one role.
pub struct Written {
    pub role: Role,
    pub entries: usize,
    /// Whether the file's content is different from what was there (a new or changed file)
    pub changed: bool,
}

/// A suffix chord as the suffix sheet writes it: with the star on its first stroke (`+*-D`), the
/// hard suffix that always attaches its text. The plain chord the rules give it (`+-D`) is left to
/// the solver plugin, which reads it as the suffix or as sounds, whichever fits the run (see
/// `site/reference/suffixes.json`). A chord that has its star already (`+*T`, also the TH sound)
/// has no hard form: it is not written, and is the solver's alone.
pub fn hard_suffix(outline: &[Stroke]) -> Option<Vec<Stroke>> {
    let mut hard = outline.to_vec();
    let first = hard.first_mut()?;
    if first.0 & Stroke::STAR != 0 {
        return None;
    }
    first.0 |= Stroke::STAR;
    Some(hard)
}

/// What an entry is defined as in the file. A suffix is an exact attach, `{^}ed`, so its stroke
/// glues its text onto whatever word came before it even when no joined outline (`TEST/+*D`)
/// exists, and with no spelling rules: `{^ed}` would let the engine's orthography reshape the
/// word (`type` + `{^ing}` is `typing`), `{^}ing` is `typeing`. Every other entry is its word as
/// written. [`crate::built`] strips the attach on the way back in.
pub fn definition(entry: &crate::generate::Entry) -> String {
    if entry.origin == Origin::Suffix { format!("{{^}}{}", entry.word) } else { written(&entry.word) }
}

/// The dictionary in `dir`, one file per role, each sorted by outline so that the same entries
/// always give the same bytes. A file that would come out as it already is, is left alone; a
/// generated file in `dir` that no role writes (an earlier layout's) is removed.
pub fn write_dictionary(generated: &Generated, dir: &Path) -> Result<Vec<Written>> {
    write_dictionary_spelled(generated, dir, &render_outline)
}

/// [`write_dictionary`], each key spelled by `spell`: the short notation where the outline's split
/// is known (`"NĪT": "night"`), raw notation where it is not (see `crate::notation`).
pub fn write_dictionary_spelled(generated: &Generated, dir: &Path, spell: &dyn Fn(&[Stroke]) -> String) -> Result<Vec<Written>> {
    let mut by_role: BTreeMap<Role, BTreeMap<String, String>> = BTreeMap::new();
    for entry in &generated.entries {
        let outline = if entry.origin == Origin::Suffix {
            let Some(hard) = hard_suffix(&entry.outline) else { continue };
            hard
        } else {
            entry.outline.clone()
        };
        by_role
            .entry(Role::of(entry.origin))
            .or_default()
            .insert(spell(&outline), definition(entry));
    }
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    let mut done = Vec::new();
    for role in Role::ALL {
        let map = by_role.remove(&role).unwrap_or_default();
        let path = dir.join(role.file_name());
        let content = serde_json::to_string_pretty(&map)?;
        let changed = write_if_different(&path, content.as_bytes())?;
        done.push(Written { role, entries: map.len(), changed });
    }
    // Which of the words file's entries are family shapes, so reading the files back
    // (`crate::built`) can rank them as the generator did. Not a dictionary file: it is not
    // `02-lyk-*`, so `deploy` never ships it and `remove_stale` never removes it.
    let family: BTreeMap<String, String> = generated
        .entries
        .iter()
        .filter(|e| e.origin == Origin::Family)
        .map(|e| (spell(&e.outline), written(&e.word)))
        .collect();
    write_if_different(&dir.join(FAMILY_FILE), serde_json::to_string_pretty(&family)?.as_bytes())?;
    let preferred: BTreeMap<String, String> = generated
        .entries
        .iter()
        .filter(|e| e.origin == Origin::Preferred)
        .map(|e| (spell(&e.outline), written(&e.word)))
        .collect();
    let preferred_path = dir.join(PREFERRED_FILE);
    if preferred.is_empty() {
        if preferred_path.exists() {
            std::fs::remove_file(&preferred_path).with_context(|| preferred_path.display().to_string())?;
        }
    } else {
        write_if_different(&preferred_path, serde_json::to_string_pretty(&preferred)?.as_bytes())?;
    }
    std::fs::write(dir.join(BUILT_STAMP), crate::version::stamp_text(crate::version::SOURCE_HASH)).with_context(|| dir.join(BUILT_STAMP).display().to_string())?;
    remove_stale(dir)?;
    Ok(done)
}

/// Write `content` to `path` unless the file already holds exactly that. Returns whether it wrote.
pub fn write_if_different(path: &Path, content: &[u8]) -> Result<bool> {
    if std::fs::read(path).is_ok_and(|existing| existing == content) {
        return Ok(false);
    }
    std::fs::write(path, content).with_context(|| path.display().to_string())?;
    Ok(true)
}

/// Files of the dropped WASM fallback plugin: generated beside the dictionary folder (`out/`) or
/// shipped into a keymux config. Removed silently wherever found, so none is ever copied or loaded.
pub const DROPPED_PLUGIN_FILES: [&str; 5] = [
    "lyk-orthographic-fallback.rs",
    "lyk-orthographic-fallback.wasm",
    "05-lyk-orthographic-fallback.rs",
    // The solver's thinned backups, from before `deploy` stopped shipping backups at all
    "backups-thin.json",
    "backups-thin.stamp",
];

/// Delete any [`DROPPED_PLUGIN_FILES`] in `dir`, saying nothing.
pub fn remove_dropped_plugin(dir: &Path) {
    for name in DROPPED_PLUGIN_FILES {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// Remove the generated dictionary files in `dir` that no role writes any more.
pub fn remove_stale(dir: &Path) -> Result<()> {
    remove_dropped_plugin(dir);
    if let Some(parent) = dir.parent() {
        remove_dropped_plugin(parent);
    }
    for entry in std::fs::read_dir(dir).with_context(|| dir.display().to_string())?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if is_generated_name(&name) && !Role::ALL.iter().any(|role| role.file_name() == name) {
            std::fs::remove_file(entry.path()).with_context(|| entry.path().display().to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_its_own_file_name() {
        let mut names: Vec<_> = Role::ALL.iter().map(|r| r.file_name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Role::ALL.len());
        assert!(names.iter().all(|n| is_generated_name(n)));
    }

    #[test]
    fn static_reserved_files_are_not_generated_names() {
        for name in ["01-lyk-commands.json", "03-lyk-punctuation.json", "04-lyk-emilys-modifiers.json"] {
            assert!(!is_generated_name(name), "{name}");
        }
    }

    #[test]
    fn a_file_with_the_same_content_is_left_alone() {
        let dir = crate::test_dir::TestDir::new("lyk-output");
        let path = dir.join("a.json");
        assert!(write_if_different(&path, b"{}").unwrap());
        assert!(!write_if_different(&path, b"{}").unwrap());
        assert!(write_if_different(&path, b"{\"A\": \"a\"}").unwrap());
    }

    #[test]
    fn stale_generated_files_go_and_others_stay() {
        let dir = crate::test_dir::TestDir::new("lyk-output-stale");
        for name in ["02-lyk-old-layout.json", "02-lyk-words.json", "01-lyk-commands.json", "notes.txt"] {
            std::fs::write(dir.join(name), "{}").unwrap();
        }
        remove_stale(&dir).unwrap();
        assert!(!dir.join("02-lyk-old-layout.json").exists());
        for kept in ["02-lyk-words.json", "01-lyk-commands.json", "notes.txt"] {
            assert!(dir.join(kept).exists(), "{kept}");
        }
    }

    #[test]
    fn the_dropped_plugin_files_are_removed_beside_and_inside_the_dictionary_folder() {
        let root = crate::test_dir::TestDir::new("lyk-dropped-plugin");
        let dir = root.join("lyk");
        std::fs::create_dir_all(&dir).unwrap();
        for name in DROPPED_PLUGIN_FILES {
            std::fs::write(root.join(name), "x").unwrap();
            std::fs::write(dir.join(name), "x").unwrap();
        }
        remove_stale(&dir).unwrap();
        for name in DROPPED_PLUGIN_FILES {
            assert!(!root.join(name).exists() && !dir.join(name).exists(), "{name}");
        }
    }
}
