//! lyk-steno-theory: generates a steno dictionary from phonetic rules.
//!
//! The rules (`rules/plover.toml`) say where each sound goes on the keyboard, in Plover theory.
//! They are judged by how many of the words Plover and Lapwing write they reproduce.

mod add;
mod analysis;
mod answer;
mod built;
mod commands;
mod corpus_extract;
mod data;
mod deploy;
#[cfg(test)]
mod dictionary_fixture;
mod fetch;
mod frequency;
mod generate;
mod interactive;
mod mistakes;
mod lookup_cache;
mod names;
mod notation;
mod num;
mod output;
mod paths;
mod phrases;
mod prose;
mod gold;
mod ipa;
mod quote;
#[cfg(test)]
mod quote_corpus;
#[cfg(test)]
mod quality;
mod ergonomics;
mod family;
mod reverse;
mod rules;
mod solve;
mod stroke;
mod study;
#[cfg(test)]
mod test_dir;
mod translate;
mod verify_lookup;
mod version;
mod view;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

/// The commands `lyk -h` lists, by hand: clap cannot group subcommands. One command a line, two
/// spaces, its name, then its one-line help; a section is a line ending in `:`. A command added to
/// `Command` that is not hidden goes here too (`every_visible_command_is_in_the_grouped_help`
/// checks it): a new everyday command goes in the Everyday section.
macro_rules! commands_help {
    () => {
        "\
Everyday:
  lookup      Look up a word, phrase or stroke in lyk, Plover and Lapwing
  translate   Turn English text or a file into strokes (any theory, any dictionary)
  explain     Show which rules wrote a word
  inventbrief Invent a brief for a word, name or phrase
  build       Build the dictionary into out/lyk
  add         Add an entry on the fly: works at once, kept in the repository
  deploy      Rebuild around your entries, report the changes, install into keymux and typeladder
  study       What a deploy would change, without installing
  fetch       Download the word and dictionary data
  where       Show the folders lyk uses and why
  mistakes    Report your misstrokes from the steno tape
"
    };
}

/// The top-level help: the grouped command list in place of clap's flat one.
const HELP_TEMPLATE: &str = concat!(
    "{about-with-newline}\n{usage-heading} {usage}\n\n",
    commands_help!(),
    "\n`lyk help <command>` or `lyk <command> --help` for one command's details.\n\nOptions:\n{options}{after-help}"
);

/// The bottom of `lyk --help` (not `-h`): the commands hidden from the list, which still work.
const MAINTAINER_HELP: &str = "\
Maintainer tools (hidden, still work): resolve (alias stroke), solve, score, mismatches, learn,
report, quote, verify-lookup, paths, family, ergonomics. `lyk <tool> --help` for each.";

#[derive(Parser)]
#[command(
    name = "lyk",
    version = version::VERSION,
    about = "Build, deploy and look up the lyk steno theory",
    help_template = HELP_TEMPLATE,
    after_long_help = MAINTAINER_HELP,
    arg_required_else_help = true
)]
struct Cli {
    /// Folder with the downloaded data
    ///
    /// Default: `LYK_DATA`, else `data` in a checkout, else `$XDG_DATA_HOME/lyk/data`; `where`
    /// shows it.
    #[arg(long, global = true)]
    data: Option<PathBuf>,
    /// Rules to use instead of the built-in ones
    #[arg(long, global = true)]
    rules: Option<PathBuf>,
    /// Do not warn that `out/lyk` is out of date
    ///
    /// Out of date: built by other rules or generator source than these. Also
    /// `LYK_NO_STALE_NOTE=1`.
    #[arg(long, global = true)]
    no_stale_check: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum Command {
    /// Print the version (the same as `--version`)
    #[command(hide = true)]
    Version,
    /// Show the folders lyk uses and why
    ///
    /// The data, out, dictionary and deploy target folders, and what decided each.
    Where,
    /// Download the word and dictionary data
    ///
    /// The pronunciation, frequency, Plover/Lapwing and other theories' data (American English).
    /// Safe to re-run.
    Fetch,
    /// Say what data was loaded and how well it covers Plover and Lapwing
    #[command(hide = true)]
    Report,
    /// Count the words the rules write the way Plover or Lapwing do
    #[command(hide = true)]
    Score {
        /// Only the this many most common words
        #[arg(long, default_value_t = 20_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Check README.md's score table instead of printing it
        ///
        /// Exits non-zero and shows the up-to-date table when it doesn't match.
        #[arg(long)]
        check_readme: bool,
        /// Like `--check-readme`, but rewrite a stale table in place
        ///
        /// Only between its own markers, instead of failing.
        #[arg(long)]
        write_readme: bool,
    },
    /// List the commonest words the rules write unlike Plover or Lapwing
    #[command(hide = true)]
    Mismatches {
        /// Only words with this many syllables
        #[arg(long, default_value_t = 1)]
        syllables: usize,
        #[arg(long, default_value_t = 40)]
        limit: usize,
        /// Only words the rules cannot write at all
        #[arg(long)]
        missing: bool,
        /// Skip the this many most common words: they get briefs
        #[arg(long, default_value_t = 0)]
        after: usize,
    },
    /// Show which keys Plover and Lapwing agree on for each sound group
    #[command(hide = true)]
    Learn {
        /// Hide groups with fewer words than this
        #[arg(long, default_value_t = 8)]
        min: usize,
        #[arg(long, default_value_t = 60)]
        limit: usize,
    },
    /// Show which rules wrote a word
    ///
    /// How the rules write a word, next to the real dictionary's own settled answer. With no
    /// word, opens the interactive lookup (all three theories, live as you type); Enter explains
    /// the line.
    Explain {
        word: Option<String>,
        /// Words to cover, most common first
        ///
        /// For the real dictionary to compare against. Matches `build`'s own default so the
        /// comparison reflects what's actually deployed.
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Build the dictionary into out/lyk
    ///
    /// Briefs first, then the rules, and say what it costs to type.
    Build {
        /// Folder to write the dictionary files to
        ///
        /// Plover JSON files, one per role (`02-lyk-words.json`, `02-lyk-backups.json`, ...); a
        /// file that would come out the same is left untouched.
        #[arg(long, default_value = paths::built_dir_text())]
        out: PathBuf,
        /// Words to cover, most common first
        ///
        /// 100,000 is already in Plover/Lapwing's own ballpark and builds in a few seconds;
        /// raising it further has diminishing returns, bounded by how many words the
        /// pronunciation data covers, not by build time.
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Another dictionary (JSON or RTF/CRE, such as Magnum's) to put in the cost tables
        #[arg(long)]
        against: Option<PathBuf>,
        /// Also print the full diagnostics
        ///
        /// Entries per source, words the rules could not place, collision and phrase counts, what a
        /// word costs next to Plover and Lapwing, keys by frequency band, the commonest words on a
        /// star, and the words costing the most extra keys over Plover. Off by default; the same
        /// conditions are asserted by `cargo test`
        #[arg(long)]
        report: bool,
        /// Write keys in raw Plover notation (TPHAOEUT), for Plover
        ///
        /// For Plover or another program that cannot read the short notation; by default a key
        /// whose split is known is spelled short (`NĪT`).
        #[arg(long)]
        raw: bool,
    },
    /// Stroke out a random quote from the web in all three theories
    ///
    /// Grabs a random quote off the web and strokes it out, lyk next to Plover and Lapwing.
    #[command(hide = true)]
    Quote {
        /// Words to cover, most common first
        ///
        /// Matches `build`'s own default so a quote shows the outlines the real, deployed
        /// dictionary actually has, not a smaller build's weaker stand-ins for words ranked past
        /// wherever a lower count cuts off (a mid-frequency word can only earn its full brevity
        /// treatment once the generator has placed enough of the words ahead of it to know what's
        /// still free).
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Try for a quote with at most this many words
        #[arg(long, default_value_t = 20)]
        words: usize,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Show every way the solver reads a stroke outline
    ///
    /// The solver is keymux's last resort when a run of strokes misses the dictionary: the word
    /// if it's one the dictionary writes, otherwise the rules' best phonetic reading of the keys,
    /// or a true miss if no reading fits them at all. With an outline (stroke notation, not a
    /// word: for a word use `lyk lookup`), every reading of it, cheapest first; with `--eval N`,
    /// how well it recovers every Nth backup's word, and `--tape` the steno tape's misses.
    #[command(hide = true)]
    Solve {
        /// A stroke outline, such as `KOPL/+PU/+TER`
        outline: Option<String>,
        /// Test against every Nth entry of the built dictionary's backups
        #[arg(long)]
        eval: Option<usize>,
        /// Also read the misses (`?` lines) of this steno tape
        #[arg(long)]
        tape: Option<PathBuf>,
        /// Write every backup the solver reads wrong here (outline, word, reading, cost, pieces)
        #[arg(long)]
        misses: Option<PathBuf>,
        /// The built dictionary to read the known outlines from
        #[arg(long, default_value = paths::built_dir_text())]
        dir: PathBuf,
        /// Words in the solver's lexicon, most common first
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Write the keymux plugin (source and blob) to this folder instead
        #[arg(long)]
        plugin: Option<PathBuf>,
        /// Print the plugin's answer for each outline of this file
        ///
        /// One a line, or an outline, a tab and the text typed before it.
        #[arg(long)]
        answers: Option<PathBuf>,
        /// Test against the outlines the rules teach for the N commonest words
        ///
        /// `explain`'s "ours": every one of two strokes or more that no dictionary entry already
        /// holds.
        #[arg(long)]
        taught: Option<usize>,
        /// Test against up to N compounds past the lexicon (`lookup`), each struck as its two words
        #[arg(long)]
        compounds: Option<usize>,
        /// Test against the giant words of this word list
        ///
        /// Monkeytype's `english_450k` words past the lexicon that split as prefixes, a word and
        /// suffixes, each piece struck as taught.
        #[arg(long)]
        giant: Option<PathBuf>,
        /// How many of `--giant`'s words to test, at most
        #[arg(long, default_value_t = 2000)]
        giant_count: usize,
        /// Test the context rule on every Nth word of running text
        ///
        /// The books in `data/corpus`: every Nth word with backups, one of its backup outlines
        /// solved without and with the text before it.
        #[arg(long)]
        context: Option<usize>,
        /// Test the name lane on every Nth name
        ///
        /// Every Nth name with a pronunciation, struck by its sounds and by its spelling (the run
        /// read after a lone `#` stroke), with the pronunciation kept and withheld.
        #[arg(long)]
        names: Option<usize>,
        /// With an outline: the text typed before it, whose last word re-ranks its readings
        #[arg(long, default_value = "")]
        after: String,
        /// With an outline: read it as a name, the way the plugin does after a lone `#` stroke
        #[arg(long)]
        name: bool,
    },
    /// Read strokes: one outline, or a pasted stream as the text it types
    ///
    /// `lookup` already reads an all-caps query as a stroke; `resolve` reads every query as
    /// stroke notation (lowercase is read as capitals), as keymux's `steno stroke`. More than
    /// one word is a stroke stream, a pasted sentence: it prints the text it types (keymux's
    /// `steno read`). With no outline, opens the interactive lookup.
    #[command(hide = true, visible_alias = "stroke")]
    Resolve {
        /// An outline such as `KAT` or `TPAEU/+HR`, or a stream such as `KAT TKOG`
        ///
        /// One word (its strokes joined with `/`) is looked up; several are typed one after
        /// another and the text printed (`KAT TKOG` types *cat dog*).
        outline: Vec<String>,
        /// Words to cover, most common first
        ///
        /// Matches `build`'s own default so a resolved reading matches what the real, deployed
        /// dictionary would do.
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        #[arg(long)]
        rebuild: bool,
    },
    /// Look up a word, phrase or stroke in lyk, Plover and Lapwing
    ///
    /// `lookup cat` lists every outline that types it in lyk, Plover and Lapwing side by side, best
    /// first, then longer words that start with it; `lookup "tell me how"` does each word of a
    /// phrase; and `lookup KAT/-D` (all caps, valid notation) finds what that stroke types instead.
    /// A word with no entry is composed from entries or spelled out, and marked (quotes, or a
    /// note). With no query, opens the interactive lookup: type, and the answer follows live.
    /// Keymux's `steno lookup` / `steno keys`, which are the same command, for its one engine setup
    /// instead of three theories.
    #[command(visible_alias = "keys")]
    Lookup {
        /// The word, phrase or stroke; leave it out for the interactive lookup
        query: Vec<String>,
        /// Also show the physical keys that press each of lyk's strokes
        #[arg(long)]
        show_keys: bool,
        /// Show only the fastest outline for each word, not every outline
        #[arg(long)]
        fast: bool,
        /// Show every outline of each word
        ///
        /// By default a word lists its best outline and at most 6 others, then a line saying how
        /// many more there are.
        #[arg(long, conflicts_with = "fast")]
        all: bool,
        /// Words to cover, most common first
        ///
        /// Matches `build`'s own default so a lookup matches the real, deployed dictionary.
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Invent a brief for any output: a word, a name or a phrase
    ///
    /// The ways the generator would write it (Plover's and Lapwing's briefs, the rules' reading,
    /// every brevity step, the star ladder; a phrase folds its words' strokes; a word with no
    /// pronunciation is written by its spelling), cheapest first, keeping those the built
    /// dictionary leaves free. A spare (another word's extra, backup or alternate) counts as free:
    /// a brief takes it. Prints the line to add to `rules/briefs.toml`.
    #[command(name = "inventbrief", visible_alias = "invent-brief")]
    Inventbrief {
        /// What the brief types: a word or a phrase
        output: Vec<String>,
        /// The word's sounds as `CMUdict` writes them (`"L IH1 K"`), for a word with none on record or a
        /// pronunciation of your own
        #[arg(long)]
        sounds: Option<String>,
        /// How many outlines to list
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// Also list the outlines something already holds, and what
        #[arg(long)]
        all: bool,
        /// Words in the dictionary, most common first (`build`'s own default)
        #[arg(long, default_value_t = 100_000)]
        common: usize,
    },
    /// Translate English text to strokes
    ///
    /// As few strokes as the theory's dictionary allows: phrase entries (`as well as`), lyk's
    /// phrasing grammar, each word's best outline, its punctuation and capitals. A word with no
    /// entry tries its capitalized entry (names) and a stem plus suffix or prefix, else is `?`
    /// (fingerspelled only with `--spell`). Text from the arguments, `-f FILE` or stdin. On a
    /// terminal: strokes over the words in columns and a summary on stderr. Piped: the plain
    /// strokes, a line per paragraph.
    Translate {
        /// The text; leave it out to read `--file` or stdin
        text: Vec<String>,
        /// Read the text from this file (`-` is stdin); repeatable
        #[arg(short, long = "file")]
        files: Vec<PathBuf>,
        /// lyk, plover, lapwing, another theory in the data's dictionaries (stened, sastened,
        /// startran, ...; `list` lists them), or a dictionary file (.json, .rtf) or folder of
        /// them. Repeatable or comma-separated: merged left to right, a later one overriding an
        /// earlier one on the same outline (a folder's files in file-name order)
        #[arg(short, long, default_value = "lyk", value_delimiter = ',')]
        theory: Vec<String>,
        /// Only the outlines, a line per paragraph (the default when piped)
        #[arg(long, conflicts_with_all = ["pretty", "tsv"])]
        strokes: bool,
        /// Strokes over words in columns, with the summary, even when piped
        #[arg(long, conflicts_with = "tsv")]
        pretty: bool,
        /// One `words<TAB>outline` row per piece
        #[arg(long)]
        tsv: bool,
        /// Words the lyk dictionary was built with (as `lookup`)
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Fingerspell a word or number with no entry and no composition (off: it is `?`)
        #[arg(long)]
        spell: bool,
    },
    /// Check that every outline lookup lists types its word in keymux
    ///
    /// An outline passes when it is an entry of the deployed dictionary (everything `deploy` ships;
    /// the backups are not shipped), else the solver plugin reading it. A sample by default (the
    /// commonest words, a random pick of the rest, phrases, names); `--full` is every word. Prints
    /// the mismatches by how the outline was listed and why, and fails if there is one.
    #[command(hide = true)]
    VerifyLookup {
        /// Check every word, phrase and name (slow)
        ///
        /// About as many solver readings as the dictionary has backups.
        #[arg(long)]
        full: bool,
        /// How many of the commonest words to check, all of their outlines
        #[arg(long, default_value_t = 400)]
        common_words: usize,
        /// How many random words beyond them
        #[arg(long, default_value_t = 300)]
        random: usize,
        /// Seed of the random pick
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// The built dictionary to read
        #[arg(long, default_value = paths::built_dir_text())]
        dir: PathBuf,
        /// Words in the dictionary, most common first (`build`'s own default)
        #[arg(long, default_value_t = 100_000)]
        common: usize,
    },
    /// List every way a word can be stroked and what became of each
    ///
    /// Every way a word can be written as joined strokes (the lattice over its sounds, cheapest
    /// first), and what became of each: kept as a backup, taken by another word, or rejected.
    /// With no word, opens the interactive lookup; Enter shows the paths of the line.
    #[command(hide = true)]
    Paths {
        word: Option<String>,
        /// How many paths to list
        #[arg(long, default_value_t = 200)]
        limit: usize,
        /// Words to cover, most common first
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Show a word's family (build, builds, building, ...) and their outlines
    ///
    /// A word's whole family (`build`, `builds`, `building`, `buildings`, ...): each member's
    /// stem and ending, its outline, its stem-plus-ending backup, and whether its outline starts
    /// from the stem's own keys. With no word, opens the interactive lookup; Enter shows the family
    /// of the line. `--report` prints the family report for the whole dictionary instead.
    #[command(hide = true)]
    Family {
        word: Option<String>,
        /// Print the family report for the whole dictionary (what `family` with no word used to do)
        #[arg(long, conflicts_with = "word")]
        report: bool,
        /// Words to cover, most common first
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Score how comfortable a stroke or word is to press, finger by finger
    ///
    /// A stroke outline or word's physical comfort, term by term: which finger reaches
    /// where, which pairs cost a transition, which finger is a gap, and the pinky tax - not just
    /// the one number `score`/`build` otherwise sum into `candidate_cost`. See `src/ergonomics.rs`.
    /// With no query, opens the interactive lookup; Enter scores the line.
    #[command(hide = true)]
    Ergonomics {
        /// A stroke outline (`KAT`, `TPAEU/+HR`) or a word (`cat`)
        ///
        /// A word is looked up against the built dictionary's own chosen outline.
        query: Option<String>,
        /// Words to cover, most common first
        ///
        /// Only matters for a word query. Matches `build`'s own default so the outline explained
        /// is the real, deployed one.
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Rebuild the dictionary instead of reading out/lyk (slow)
        ///
        /// Generates it from scratch (tens of seconds) instead of reading back the one `build`
        /// wrote to `out/lyk`: only for a change to the rules or briefs not built yet.
        #[arg(long)]
        rebuild: bool,
    },
    /// Moved to typeladder (its own package): prints where to go
    #[command(hide = true)]
    Practice {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        rest: Vec<String>,
    },
    /// Moved to typeladder (`typeladder vocab`): prints where to go
    #[command(hide = true)]
    Vocab {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        rest: Vec<String>,
    },
    /// Report your misstrokes from the steno tape
    ///
    /// Undone near-misses, key-level errors, trend; `--drill` makes a personal drill set. Runs
    /// once, reads the tape read-only, writes only to out/mistakes/.
    Mistakes {
        /// The steno tape
        #[arg(long, default_value = "~/.local/state/keymux/steno-tape.txt")]
        tape: PathBuf,
        /// The built dictionary
        #[arg(long, default_value = paths::built_dir_text())]
        dict: PathBuf,
        /// Only the last N days of typing on the tape
        #[arg(long)]
        last: Option<usize>,
        /// Only days from this date on (YYYY-MM-DD)
        ///
        /// The tape has no dates, so this is approximate: prefer --last.
        #[arg(long)]
        since: Option<String>,
        /// Fewest mistakes for a row to be listed
        #[arg(long, default_value_t = 3)]
        min_errors: usize,
        /// Fewest attempts for a row ranked by error rate
        #[arg(long, default_value_t = 20)]
        min_attempts: usize,
        /// Rows per table
        #[arg(long, default_value_t = 15)]
        top: usize,
        /// Print the report as JSON
        #[arg(long)]
        json: bool,
        /// Write the drills (site Practice page) and monkeytype-drill.txt instead of a report
        #[arg(long)]
        drill: bool,
        /// Where `--drill` writes the drill JSON
        ///
        /// Default `out/mistakes/drills.json`; `site/local/my-drills.json` loads itself.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Words in the Monkeytype export
        #[arg(long, default_value_t = 150)]
        words: usize,
    },
    /// Add an entry on the fly: it works at once and is kept in the repository
    ///
    /// `lyk add vias` suggests free outlines and asks; `lyk add vias VÔ*Z` saves that one.
    /// Outlines are alias or raw notation. Entries go to `rules/added.json` (committed, and
    /// pushed after a quiet hour) and into keymux's lyk folder.
    Add {
        /// What the outline should type (quote it if it has spaces)
        text: Option<String>,
        /// The outline; left out, free ones are suggested
        outline: Option<String>,
        /// Keep it on this machine: keymux's 00-user.json, never the repository
        #[arg(long)]
        private: bool,
        /// Replace what the outline types now without asking (with `--remove` on a built-in
        /// outline: unbind it without asking)
        #[arg(long)]
        force: bool,
        /// Unbind an outline: take back your added entry on it; on a built-in outline, offer to
        /// unbind that (an added `{:deleted}` entry)
        #[arg(long, value_name = "OUTLINE", conflicts_with_all = ["text", "private", "list", "remove_text"])]
        remove: Option<String>,
        /// Take back every added entry that types this text
        #[arg(long, value_name = "TEXT", conflicts_with_all = ["text", "private", "force", "list"])]
        remove_text: Option<String>,
        /// List the added entries
        #[arg(long, conflicts_with_all = ["text", "private", "force"])]
        list: bool,
        /// keymux's `steno_add_save` hook
        #[arg(long, hide = true)]
        save_hook: bool,
        /// Push the entry commits (the quiet-hour timer runs this)
        #[arg(long, hide = true)]
        push_now: bool,
        /// Where keymux's lyk config lives
        #[arg(long, default_value = "~/.config/keymux/steno/lyk")]
        to: PathBuf,
    },
    /// What `deploy` would change, without installing anything
    ///
    /// Rebuilds around your entries (`rules/added.json`, the private `00-user.json`) when they or
    /// the theory changed (an unchanged build is reused), then prints the report `deploy` prints:
    /// your entries, conflicts, the outlines that changed against the last deploy, drilled words
    /// that moved, and the quote corpus numbers before and after
    Study {
        /// Where keymux's lyk config lives
        #[arg(long, default_value = "~/.config/keymux/steno/lyk")]
        to: PathBuf,
        /// Words to cover, most common first
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
    },
    /// Rebuild around your entries, report the changes, install into keymux and typeladder
    ///
    /// Rebuilds the dictionary with your own entries as guidance (`rules/added.json` as preferred
    /// outlines, the private `00-user.json` as reserved strokes) when anything that decides it
    /// changed, reusing the last build otherwise; prints what changed against the last deploy (see
    /// `study`); then hands it to every installed target: copy it into the live keymux config with
    /// the reserved stroke tables (only when keymux is installed), and write typeladder's
    /// `dictionaries/lyk.codes.json` (only when typeladder is installed)
    Deploy {
        /// Where keymux's lyk config lives
        #[arg(long, default_value = "~/.config/keymux/steno/lyk")]
        to: PathBuf,
        /// Words to cover, most common first
        #[arg(long, default_value_t = 100_000)]
        common: usize,
        /// Briefs to use instead of the built-in ones
        #[arg(long)]
        briefs: Option<PathBuf>,
        /// Deploy without running `keymux steno validate` on the files first
        #[arg(long, conflicts_with_all = ["strict_validate", "rollback"])]
        no_validate: bool,
        /// Stop on validator warnings too (default: only errors stop the deploy)
        #[arg(long, conflicts_with = "rollback")]
        strict_validate: bool,
        /// Undo the last deploy and do nothing else
        ///
        /// Restores the files the last deploy replaced (kept in `.lyk-previous` beside the
        /// folder).
        #[arg(long, conflicts_with = "briefs")]
        rollback: bool,
        /// Deploy to this target alone, installed or not (default: every installed target)
        #[arg(long, value_enum, conflicts_with_all = ["no_keymux", "no_typeladder"])]
        only: Option<deploy::Target>,
        /// Leave keymux out
        #[arg(long)]
        no_keymux: bool,
        /// Leave typeladder out
        #[arg(long)]
        no_typeladder: bool,
    },
}

/// `lyk practice` and `lyk vocab` moved to typeladder, a separate package.
fn moved_to_typeladder() -> Result<()> {
    let installed = deploy::installed("typeladder", &std::env::var_os("PATH").unwrap_or_default(), &deploy::pacman_has);
    let how = if installed { "run `typeladder` (`typeladder vocab` for the vocabulary)" } else { "install typeladder, then run `typeladder`" };
    bail!(
        "the typing test moved to typeladder: {how}. Your progress: `typeladder import --from-lyk --lyk-state out` from a checkout (or with lyk's state folder). `lyk deploy` gives typeladder lyk's outlines as hints."
    )
}

fn expand_home(path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), std::env::var_os("HOME")) {
        (Ok(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => path.to_path_buf(),
    }
}

#[allow(clippy::too_many_lines)]
fn main() -> Result<()> {
    let cli = Cli::parse();
    version::silence_stale_note(cli.no_stale_check || std::env::var_os("LYK_NO_STALE_NOTE").is_some_and(|v| !v.is_empty() && v != "0"));
    paths::set_data_flag(cli.data.as_deref());
    let data_dir = paths::data_dir();
    let needs_data = !matches!(
        cli.command,
        Command::Version | Command::Where | Command::Fetch | Command::Mistakes { .. } | Command::Practice { .. } | Command::Vocab { .. } | Command::Add { .. } | Command::Deploy { rollback: true, .. }
    );
    if needs_data {
        paths::require_data(&data_dir)?;
    }
    let setup =
        |common: Option<usize>| analysis::Setup::load(&data_dir, cli.rules.as_deref(), common);
    match &cli.command {
        Command::Version => {
            println!("{}", version::version_line());
            Ok(())
        }
        Command::Where => {
            print!("{}", paths::report(&expand_home(Path::new("~/.config/keymux/steno/lyk"))));
            Ok(())
        }
        Command::Fetch => fetch::run(&data_dir),
        Command::Add { text, outline, private, force, remove, remove_text, list, save_hook, push_now, to } => {
            let to = std::env::var_os("LYK_KEYMUX_DIR").map_or_else(|| expand_home(to), PathBuf::from);
            if *push_now {
                add::push_now()
            } else if *save_hook {
                add::save_hook(&to)
            } else if *list {
                add::list()
            } else if let Some(outline) = remove {
                add::remove(outline, *force, &to)
            } else if let Some(text) = remove_text {
                add::remove_text(text, &to)
            } else {
                let request = add::Request { text: text.clone(), outline: outline.clone(), private: *private, force: *force };
                let rules = cli.rules.as_deref();
                let ideas = |text: &str| commands::add_ideas(&data_dir, rules, text).unwrap_or_default();
                add::run(request, &to, &ideas)
            }
        }
        Command::Report => data::report(&data_dir),
        Command::Score {
            common,
            briefs,
            check_readme,
            write_readme,
        } => {
            let setup = setup(Some(*common))?;
            let briefs = generate::Briefs::from_path(briefs.as_deref())?;
            if *check_readme || *write_readme {
                analysis::check_readme(&setup, &briefs, *common, Path::new("README.md"), *write_readme)
            } else {
                analysis::score(&setup, &briefs, *common)
            }
        }
        Command::Mismatches {
            syllables,
            limit,
            missing,
            after,
        } => {
            analysis::mismatches(&setup(None)?, *syllables, *limit, *missing, *after);
            Ok(())
        }
        Command::Learn { min, limit } => {
            analysis::learn(&setup(None)?, *min, *limit);
            Ok(())
        }
        Command::Explain { word, common, briefs, rebuild } => {
            commands::run_explain(&setup, word.as_deref(), *common, briefs.as_deref(), *rebuild)
        }
        Command::Build {
            out,
            common,
            briefs,
            against,
            report,
            raw,
        } => {
            let setup = setup(Some(*common))?;
            let mut briefs = generate::Briefs::from_path(briefs.as_deref())?;
            briefs.pins = generate::pins::Pins::current(out)?;
            let against = against
                .as_deref()
                .map(|path| -> Result<_> {
                    let name = path.file_stem().map_or_else(|| "other".to_owned(), |s| s.to_string_lossy().into_owned());
                    Ok((name, data::load_words(path)?))
                })
                .transpose()?;
            generate::build(&setup, &briefs, *common, out, against.as_ref(), *report, *raw)
        }
        Command::Quote {
            common,
            briefs,
            words,
            rebuild,
        } => {
            let setup = setup(Some(*common))?;
            let entries = commands::dictionary_entries(&setup, briefs.as_deref(), *common, *rebuild)?;
            quote::run(&setup, &entries, *words)
        }
        Command::Solve { outline, eval, tape, misses, dir, common, plugin, answers, taught, compounds, giant, giant_count, context, names, after, name } => {
            let has_mode = eval.is_some() || tape.is_some() || plugin.is_some() || answers.is_some() || taught.is_some() || compounds.is_some() || giant.is_some() || context.is_some() || names.is_some();
            solve::check_args(outline.as_deref(), has_mode)?;
            solve::run(&setup(Some(*common))?, &solve::Options {
                outline: outline.as_deref(), eval: *eval, tape: tape.as_deref(), misses: misses.as_deref(), dir, common: *common, plugin: plugin.as_deref(), answers: answers.as_deref(), taught: *taught, compounds: *compounds,
                giant: giant.as_deref(), giant_count: *giant_count, context: *context, names: *names, corpus: &data_dir.join("corpus"), after, name: *name,
            })
        }
        Command::Resolve { outline, common, briefs, rebuild } => {
            if let Some(stream) = commands::stroke_stream(outline) {
                return commands::run_read_stream(&stream);
            }
            let outline = (!outline.is_empty()).then(|| outline.join(" "));
            let options = commands::LookupOptions { stroke_mode: true, ..Default::default() };
            commands::run_lookup(&setup, (&data_dir, cli.rules.as_deref()), outline.as_deref(), options, *common, briefs.as_deref(), *rebuild)
        }
        Command::Lookup { query, show_keys, fast, all, common, briefs, rebuild } => {
            let query = (!query.is_empty()).then(|| query.join(" "));
            let options = commands::LookupOptions { show_keys: *show_keys, fast: *fast, all: *all, stroke_mode: false };
            for (outline, text) in query.as_deref().map_or_else(Vec::new, add::matching) {
                println!("added: {outline} → {text:?}");
            }
            commands::run_lookup(&setup, (&data_dir, cli.rules.as_deref()), query.as_deref(), options, *common, briefs.as_deref(), *rebuild)
        }
        Command::Inventbrief { output, sounds, limit, all, common } => {
            let mut setup = setup(Some(*common))?;
            let entries = commands::dictionary_entries(&setup, None, *common, false)?;
            commands::run_invent_brief(&mut setup, &entries, &output.join(" "), sounds.as_deref(), *limit, *all)
        }
        Command::Translate { text, files, theory, strokes, pretty, tsv, common, spell } => {
            let mode = translate::Mode::pick(*tsv, *strokes, *pretty, std::io::IsTerminal::is_terminal(&std::io::stdout()));
            commands::run_translate((&data_dir, cli.rules.as_deref()), text, files, theory, mode, *common, *spell)
        }
        Command::VerifyLookup { full, common_words, random, seed, dir, common } => {
            let sampling = if *full {
                verify_lookup::Sampling { seed: *seed, ..verify_lookup::Sampling::FULL }
            } else {
                verify_lookup::Sampling { common: *common_words, rest: *random, seed: *seed, ..verify_lookup::Sampling::FAST }
            };
            verify_lookup::run(&setup(Some(*common))?, (&data_dir, cli.rules.as_deref()), dir, *common, sampling)
        }
        Command::Paths { word, limit, common, briefs, rebuild } => {
            commands::run_paths(&setup, word.as_deref(), *limit, *common, briefs.as_deref(), *rebuild)
        }
        Command::Family { word, report, common, briefs, rebuild } => {
            commands::run_family(&setup, word.as_deref(), *report, *common, briefs.as_deref(), *rebuild)
        }
        Command::Ergonomics { query, common, briefs, rebuild } => {
            commands::run_ergonomics(&setup, query.as_deref(), *common, briefs.as_deref(), *rebuild)
        }
        Command::Practice { .. } | Command::Vocab { .. } => moved_to_typeladder(),
        Command::Mistakes { tape, dict, last, since, min_errors, min_attempts, top, json, drill, out, words } => {
            let tape = expand_home(tape);
            mistakes::run(&mistakes::Options {
                tape: &tape,
                dict,
                last: *last,
                since: since.as_deref(),
                min_errors: *min_errors,
                min_attempts: *min_attempts,
                top: *top,
                json: *json,
                drill: *drill,
                out: out.as_deref(),
                words: *words,
            })
        }
        Command::Deploy { to, rollback: true, only, no_keymux, no_typeladder, .. } => {
            commands::deploy_rollback(to, deploy::Select::from_flags(*only, *no_keymux, *no_typeladder))
        }
        Command::Deploy { to, common, briefs, no_validate, strict_validate, rollback: false, only, no_keymux, no_typeladder } => {
            let validate = if *no_validate {
                deploy::Validate::Skip
            } else if *strict_validate {
                deploy::Validate::Strict
            } else {
                deploy::Validate::Errors
            };
            let setup = setup(Some(*common))?;
            let inputs = commands::Inputs { common: *common, briefs: briefs.as_deref(), rules: cli.rules.as_deref(), data: &data_dir };
            commands::deploy(&setup, &inputs, to, Some((validate, deploy::Select::from_flags(*only, *no_keymux, *no_typeladder))))
        }
        Command::Study { to, common, briefs } => {
            let setup = setup(Some(*common))?;
            let inputs = commands::Inputs { common: *common, briefs: briefs.as_deref(), rules: cli.rules.as_deref(), data: &data_dir };
            commands::deploy(&setup, &inputs, to, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_version_subcommand_works_but_is_in_no_help() {
        let mut command = Cli::command();
        assert!(Cli::try_parse_from(["lyk", "version"]).is_ok());
        let top = command.render_help().to_string();
        let long = command.render_long_help().to_string();
        for help in [top, long] {
            assert!(!help.lines().any(|l| l.trim_start().starts_with("version")), "{help}");
        }
        assert!(command.get_subcommands().any(|c| c.get_name() == "version" && c.is_hide_set()));
    }

    /// The command names `commands_help!` lists: each indented line's first word.
    fn listed_commands() -> Vec<&'static str> {
        commands_help!()
            .lines()
            .filter(|l| l.starts_with("  "))
            .filter_map(|l| l.split_whitespace().next())
            .collect()
    }

    #[test]
    fn every_visible_command_is_in_the_grouped_help() {
        let command = Cli::command();
        let real: Vec<&str> = command.get_subcommands().map(clap::Command::get_name).collect();
        let listed = listed_commands();
        for name in &listed {
            assert!(real.contains(name), "the grouped help lists `{name}`, which is not a command");
        }
        for sub in command.get_subcommands().filter(|c| !c.is_hide_set()) {
            assert!(listed.contains(&sub.get_name()), "`{}` is not hidden but missing from the grouped help", sub.get_name());
        }
        let help = command.clone().render_help().to_string();
        for name in &listed {
            assert!(help.contains(&format!("  {name} ")), "{help}");
        }
    }

    #[test]
    fn the_short_help_fits_a_screen_and_the_long_help_names_the_maintainer_tools() {
        let mut command = Cli::command();
        let short = command.render_help().to_string();
        assert!(short.lines().count() <= 30, "{short}");
        assert!(short.lines().all(|l| l.chars().count() <= 120), "{short}");
        assert!(!short.contains("Maintainer tools"), "{short}");
        assert!(!short.contains("  score "), "a maintainer tool is not in the short list: {short}");
        let long = command.render_long_help().to_string();
        assert!(long.contains("Maintainer tools (hidden, still work)"), "{long}");
        let tools = MAINTAINER_HELP.split_once(':').unwrap().1;
        let named: Vec<&str> = tools
            .split([',', '.', ' ', '\n'])
            .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
            .filter(|w| !matches!(*w, "alias" | "lyk" | "for" | "each"))
            .collect();
        for sub in command.get_subcommands().filter(|c| c.is_hide_set()) {
            if matches!(sub.get_name(), "version" | "practice" | "vocab") {
                continue;
            }
            assert!(named.contains(&sub.get_name()), "hidden `{}` is not named in the long help", sub.get_name());
        }
        for name in named {
            assert!(command.find_subcommand(name).is_some(), "`{name}` is not a command");
        }
    }

    #[test]
    fn the_hidden_tools_still_parse_and_bare_lyk_shows_the_help() {
        for args in [&["lyk", "score", "--check-readme"][..], &["lyk", "solve", "KAT"], &["lyk", "stroke", "KAT"], &["lyk", "quote"], &["lyk", "paths", "cat"]] {
            assert!(Cli::try_parse_from(args).is_ok(), "{args:?}");
        }
        let err = Cli::try_parse_from(["lyk"]).err().unwrap();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn the_version_flag_prints_the_baked_in_version() {
        let err = Cli::try_parse_from(["lyk", "-V"]).err().unwrap();
        assert_eq!(err.to_string().trim(), version::version_line());
    }
}
