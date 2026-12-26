//! The commands a POSIX shell script runs, read with `tree-sitter-bash`.
//!
//! Quoted arguments are one word and here-document bodies are data, unless a
//! shell runs them: `-c` scripts, `eval`, `trap`, `su -c`, `ssh`, and
//! here-documents, here-strings or `echo` output fed to a shell.

use crate::gh_api_shell::redirect_words::command_words;
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

mod consumer;
mod nested;
mod run_steps;
mod stdin;
pub(crate) mod steps;
mod text;
mod word;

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
}

impl Command {
    /// `echo` and `printf` print their arguments instead of running them.
    pub fn prints_arguments(&self) -> bool {
        stdin::printed_command(&self.words).is_some()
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
        commands: Vec::new(),
        comments: Vec::new(),
        unread: Vec::new(),
    };
    let tree = tree(source)?;
    let place = Place {
        parent: None,
        depth: 0,
        arrays,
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
}

fn tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(source, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// Read text that a command runs, keeping it for text matching when that fails.
fn read(source: Text, place: Place, script: &mut Script) {
    match tree(&source.text).filter(|_| place.depth <= 8) {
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
                push(node, words, place, script);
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

fn push(node: Node<'_>, words: Vec<Word>, place: Place, script: &mut Script) {
    let command = Command {
        words,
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
