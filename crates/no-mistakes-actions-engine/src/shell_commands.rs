//! The commands a POSIX shell script runs, read with `tree-sitter-bash`.
//!
//! Quoted arguments are one word and here-document bodies are data, unless a
//! shell runs them: `-c` scripts, `eval`, `trap`, `su -c`, `ssh`, and
//! here-documents, here-strings or `echo` output fed to a shell.

use crate::redirect_words::command_words;
use std::ops::Range;

mod consumer;
mod nested;
mod run_steps;
mod stdin;
pub mod steps;
mod text;
mod walk;
mod word;

pub use run_steps::{run_steps, RunStep};
pub use text::Text;
use walk::{read, tree, walk};

/// One decoded argument.
#[derive(Clone)]
pub struct Word {
    /// Text after quote removal. Variables stay as written. In a command's
    /// words, a modeled `echo` or `printf` substitution is its output; other
    /// substitutions are `$_`. Their commands are also listed separately.
    pub value: Text,
    /// The word holds no expansion, so `value` is what the program receives.
    pub literal: bool,
    /// The shell may make several words, or none, of this one.
    splits: bool,
    /// Byte offset of the word in the script.
    pub offset: usize,
}

impl Word {
    pub fn text(&self) -> &str {
        &self.value.text
    }

    /// The text after the last `/`, so `/usr/bin/git` is `git`.
    pub fn base_name(&self) -> &str {
        self.text().rsplit('/').next().unwrap_or(self.text())
    }
}

pub struct Command {
    /// The command name and its arguments, without assignments or redirects.
    pub words: Vec<Word>,
    /// Byte range in the script; `None` for a command read from quoted text
    /// or a here-document.
    pub range: Option<Range<usize>>,
    /// The command whose argument or input holds this one.
    pub parent: Option<usize>,
    /// Whether this command is `echo`/`printf` whose output is known to be
    /// only displayed (or was already modeled into its consumer).
    pub(crate) prints_only: bool,
    /// Printed text saved to a literal file referenced by a later command.
    pub saved_output: bool,
}

impl Command {
    /// `echo` and `printf` print their arguments instead of running them.
    pub fn prints_arguments(&self) -> bool {
        stdin::printed_command(&self.words).is_some()
    }

    /// `echo` and `printf` whose output is proven display-only (or already
    /// consumed into its modeled target).
    pub fn prints_only(&self) -> bool {
        self.prints_only
    }

    /// Whether this command itself delegates execution to its parsed nested
    /// script without trailing positional arguments.
    pub fn delegates_to_nested(&self) -> bool {
        let Some((head, rest)) = stdin::command_head(&self.words) else {
            return false;
        };
        match head.base_name() {
            "eval" | "ssh" => true,
            name if nested::is_shell(name) => {
                nested::shell_script(rest).is_some_and(|(_, trailing)| !trailing)
            }
            _ => false,
        }
    }
}

/// Text that a command runs but the grammar cannot read.
pub struct Unread {
    pub value: Text,
    pub parent: Option<usize>,
}

pub struct Script {
    pub commands: Vec<Command>,
    pub comments: Vec<Range<usize>>,
    pub unread: Vec<Unread>,
}

/// `None` when the grammar cannot read the script itself.
pub fn parse_script(source: &str) -> Option<Script> {
    parse_inventory(source, true)
}

pub fn parse_inventory(source: &str, arrays: bool) -> Option<Script> {
    let mut script = Script {
        commands: Vec::new(),
        comments: Vec::new(),
        unread: Vec::new(),
    };
    let tree = tree(source)?;
    let place = Place {
        parent: None,
        depth: 0,
        arrays,
        ifs_modified: false,
        stdout_printed: true,
    };
    walk(&Text::whole(source), tree.root_node(), place, &mut script);
    Some(script)
}

/// The nesting of the text being read.
#[derive(Clone, Copy)]
struct Place {
    parent: Option<usize>,
    depth: usize,
    arrays: bool,
    ifs_modified: bool,
    stdout_printed: bool,
}
