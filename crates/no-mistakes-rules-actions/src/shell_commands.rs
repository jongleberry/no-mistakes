//! The commands a POSIX shell script runs, read with `tree-sitter-bash`.
//!
//! Quoted arguments are one word and here-document bodies are data, unless a
//! shell runs them: `-c` scripts, `eval`, `trap`, `su -c`, `ssh`, and
//! here-documents, here-strings or `echo` output fed to a shell.

use crate::gh_api_shell::redirect_words::command_words;
use std::ops::Range;
use tree_sitter::Node;

mod assignments;
mod consumer;
mod execution;
mod nested;
mod parse;
mod run_steps;
mod stdin;
pub(crate) mod steps;
mod text;
mod word;

pub(crate) use assignments::Assignment;
pub(crate) use run_steps::run_step_occurrences;
pub use run_steps::{run_steps, RunStep};
pub use text::Text;

/// One decoded argument.
pub struct Word {
    /// Text after quote removal. Variables stay as written; a command or
    /// process substitution is `$_`, and its commands are listed separately.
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

pub struct Command {
    /// The command name and its arguments, without assignments or redirects.
    pub words: Vec<Word>,
    /// The words are an array literal, not a command the shell executes here.
    pub array_literal: bool,
    /// Prefix assignments whose environment this command passes to its children.
    pub environment: Vec<assignments::Assignment>,
    /// The command definitely runs when its enclosing script runs.
    pub definitely_runs: bool,
    /// Byte range in the script; `None` for a command read from quoted text
    /// or a here-document.
    pub range: Option<Range<usize>>,
    /// The command whose argument or input holds this one.
    pub parent: Option<usize>,
}

impl Command {
    /// `echo` and `printf` print their arguments instead of running them.
    pub fn prints_arguments(&self) -> bool {
        self.words
            .first()
            .is_some_and(|word| matches!(word.base_name(), "echo" | "printf"))
    }
}

/// Text that a command runs but the grammar cannot read.
pub struct Unread {
    pub value: Text,
    pub parent: Option<usize>,
}

pub struct Script {
    pub(crate) assignments: Vec<assignments::Assignment>,
    pub commands: Vec<Command>,
    pub comments: Vec<Range<usize>>,
    pub unread: Vec<Unread>,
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
    };
    let tree = parse::tree(source)?;
    let place = Place {
        parent: None,
        depth: 0,
        arrays,
    };
    walk(&Text::whole(source), tree.root_node(), place, &mut script);
    script
        .assignments
        .sort_by_key(|assignment| assignment.offset);
    Some(script)
}

/// The nesting of the text being read.
#[derive(Clone, Copy)]
struct Place {
    parent: Option<usize>,
    depth: usize,
    arrays: bool,
}

/// Read text that a command runs, keeping it for text matching when that fails.
fn read(source: Text, place: Place, script: &mut Script) {
    match parse::tree(&source.text).filter(|_| place.depth <= 8) {
        Some(tree) => walk(&source, tree.root_node(), place, script),
        None => script.unread.push(Unread {
            value: source,
            parent: place.parent,
        }),
    }
}

fn walk(source: &Text, root: Node<'_>, place: Place, script: &mut Script) {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "comment" if place.depth == 0 => script.comments.push(node.byte_range()),
            "variable_assignment" => {
                if let Some(assignment) = assignments::read(source, node, place.parent) {
                    script.assignments.push(assignment);
                }
            }
            "for_statement" => {
                if let Some(assignment) =
                    assignments::read_loop_variable(source, node, place.parent)
                {
                    script.assignments.push(assignment);
                }
            }
            "command" | "array" if place.arrays || node.kind() == "command" => {
                let nodes: Vec<_> = if node.kind() == "command" {
                    command_words(node)
                } else {
                    node.named_children(&mut node.walk()).collect()
                };
                let words = nodes
                    .into_iter()
                    .map(|child| word::decode(source, child))
                    .collect();
                push(source, node, words, place, script);
            }
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, node, place, script);
            }
            "pipeline" => stdin::read_pipeline(source, node, place, script),
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
}

fn push(source: &Text, node: Node<'_>, words: Vec<Word>, place: Place, script: &mut Script) {
    let environment = node
        .named_children(&mut node.walk())
        .filter(|child| child.kind() == "variable_assignment")
        .filter_map(|child| assignments::read_prefix(source, child, place.parent))
        .collect();
    let command = Command {
        words,
        array_literal: node.kind() == "array",
        environment,
        definitely_runs: execution::definitely_runs(node),
        range: (place.depth == 0).then(|| node.byte_range()),
        parent: place.parent,
    };
    let inner = nested::scripts(&command);
    let index = script.commands.len();
    script.commands.push(command);
    for source in inner {
        let inner_place = Place {
            parent: Some(index),
            depth: place.depth + 1,
            ..place
        };
        read(source, inner_place, script);
    }
}
