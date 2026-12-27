//! The commands a POSIX shell script runs, read with `tree-sitter-bash`.
//!
//! Quoted arguments are one word and here-document bodies are data, unless a
//! shell runs them: `-c` scripts, `eval`, `trap`, `su -c`, `ssh`, and
//! here-documents, here-strings or `echo` output fed to a shell.

use crate::gh_api_shell::redirect_words::command_words;
use rustc_hash::FxHashMap;
use std::ops::Range;

mod assignments;
mod consumer;
pub(crate) mod docker_run;
mod env_writes;
mod execution;
mod nested;
mod parse;
mod place;
mod run_steps;
mod stdin;
pub(crate) mod steps;
mod text;
mod walk;
mod walk_push;
mod word;

pub(crate) use assignments::Assignment;
pub(crate) use env_writes::EnvWrite;
pub(crate) use nested::{
    container_command_boundary, container_environment_position, container_executable_position,
    executable, invoked_shell_mode, launcher_command,
};
pub(crate) use place::Place;
pub(crate) use run_steps::run_step_occurrences;
pub use run_steps::{run_steps, RunStep};
pub use text::Text;
pub(crate) use walk::FunctionDefinition;
use walk::{read, walk};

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
    /// Byte range of the word as written in the top-level script.
    pub span: Range<usize>,
}

impl Word {
    pub fn text(&self) -> &str {
        &self.value.text
    }

    /// The text after the last `/`, so `/usr/bin/git` is `git`.
    pub fn base_name(&self) -> &str {
        self.text().rsplit('/').next().unwrap_or(self.text())
    }

    /// The shell may make several words, or none, of this one.
    pub(crate) fn may_split(&self) -> bool {
        self.splits
    }
}

/// The pipeline one command belongs to, with the absolute end of that pipeline.
#[derive(Clone, Copy)]
pub(crate) struct PipelinePosition {
    pub(crate) end: usize,
}

pub struct Command {
    /// The command name and its arguments, without assignments or redirects.
    pub words: Vec<Word>,
    /// The words are an array literal, not a command the shell executes here.
    pub array_literal: bool,
    /// Prefix assignments whose environment this command passes to its children.
    pub environment: Vec<assignments::Assignment>,
    /// The command definitely runs when its enclosing script runs.
    pub definitely_runs: bool,
    /// A shell operator or negation can let the script continue after this command fails.
    pub(crate) failure_may_be_tolerated: bool,
    /// The shell starts the command without waiting for it before the next command.
    pub backgrounded: bool,
    /// Simple commands whose success is required before this one in an `&&` chain.
    pub(crate) and_dependencies: Vec<Range<usize>>,
    /// Byte range in the script; `None` for a command read from quoted text
    /// or a here-document.
    pub range: Option<Range<usize>>,
    /// The command whose argument or input holds this one.
    pub parent: Option<usize>,
    /// This command runs inside a command substitution subshell.
    pub(crate) in_command_substitution: bool,
    /// This command runs inside an asynchronous process substitution.
    pub(crate) in_process_substitution: bool,
    /// This command runs inside a parenthesized subshell.
    pub(crate) in_subshell: bool,
    /// The innermost parenthesized subshell's range in the top-level script.
    pub(crate) subshell_scope: Option<(usize, usize)>,
    pub(crate) pipeline: Option<PipelinePosition>,
    /// Whether this command is `echo`/`printf` whose output is known to be
    /// only displayed (or was already modeled into its consumer).
    pub(crate) prints_only: bool,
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
    pub(crate) fn delegates_to_nested(&self) -> bool {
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
    pub(crate) env_writes: Vec<env_writes::EnvWrite>,
    pub(crate) functions: Vec<FunctionDefinition>,
    pipeline_positions: FxHashMap<usize, PipelinePosition>,
    pub(crate) assignments: Vec<assignments::Assignment>,
    pub commands: Vec<Command>,
    pub comments: Vec<Range<usize>>,
    pub unread: Vec<Unread>,
    /// Executable nested scripts whose caller-side expansion cannot be read.
    pub unread_shell: Vec<Unread>,
    stdin_inputs: Vec<stdin::Input>,
}

/// `None` when the grammar cannot read the script itself.
pub fn parse_script(source: &str) -> Option<Script> {
    parse_inventory(source, true)
}

pub(crate) fn parse_inventory(source: &str, arrays: bool) -> Option<Script> {
    let mut script = Script {
        assignments: Vec::new(),
        commands: Vec::new(),
        comments: Vec::new(),
        unread: Vec::new(),
        unread_shell: Vec::new(),
        stdin_inputs: Vec::new(),
        env_writes: Vec::new(),
        functions: Vec::new(),
        pipeline_positions: FxHashMap::default(),
    };
    let tree = parse::tree(source)?;
    let place = Place {
        parent: None,
        depth: 0,
        arrays,
        ifs_modified: false,
        stdout_printed: true,
        command_substitution: false,
        process_substitution: false,
        subshell: false,
        subshell_scope: None,
        pipeline: None,
    };
    walk(&Text::whole(source), tree.root_node(), place, &mut script);
    stdin::drain(&mut script);
    script
        .assignments
        .sort_by_key(|assignment| assignment.offset);
    Some(script)
}
