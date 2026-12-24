//! The commands a POSIX shell script runs, read with `tree-sitter-bash`.
//!
//! Quoted arguments are one word and here-document bodies are data, unless a
//! shell runs them: `-c` scripts, `eval`, `trap`, `su -c`, `ssh`, and
//! here-documents, here-strings or `echo` output fed to a shell.

use crate::gh_api_shell::redirect_words::command_words;
use std::ops::Range;
use tree_sitter::{Node, Parser};

mod nested;
mod run_steps;
mod stdin;
mod word;

pub use run_steps::{run_steps, RunStep};

/// One decoded argument.
pub struct Word {
    /// Text after quote removal. Variables stay as written; a command or
    /// process substitution is `$_`, and its commands are listed separately.
    pub text: String,
    /// The word holds no expansion, so `text` is what the program receives.
    pub literal: bool,
    /// Byte offset in the script. Inside a quoted script this is approximate:
    /// it never passes the word's true position.
    pub offset: usize,
}

impl Word {
    /// The text after the last `/`, so `/usr/bin/git` is `git`.
    pub fn base_name(&self) -> &str {
        self.text.rsplit('/').next().unwrap_or(&self.text)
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
        self.words
            .first()
            .is_some_and(|word| matches!(word.base_name(), "echo" | "printf"))
    }
}

pub struct Script {
    pub commands: Vec<Command>,
    pub comments: Vec<Range<usize>>,
}

/// `None` when the grammar cannot read the script, or one that it runs.
pub fn parse_script(source: &str) -> Option<Script> {
    let mut script = Script {
        commands: Vec::new(),
        comments: Vec::new(),
    };
    let place = Place {
        base: 0,
        parent: None,
        depth: 0,
    };
    read(source, place, &mut script)?;
    Some(script)
}

/// Where the text being read sits in the top script.
#[derive(Clone, Copy)]
struct Place {
    base: usize,
    parent: Option<usize>,
    depth: usize,
}

fn read(source: &str, place: Place, script: &mut Script) -> Option<()> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() || place.depth > 8 {
        return None;
    }
    walk(source, tree.root_node(), place, script)
}

fn walk(source: &str, root: Node<'_>, place: Place, script: &mut Script) -> Option<()> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "comment" if place.depth == 0 => script.comments.push(node.byte_range()),
            "command" | "array" => {
                let nodes: Vec<_> = if node.kind() == "command" {
                    command_words(node)
                } else {
                    node.named_children(&mut node.walk()).collect()
                };
                let words = nodes
                    .into_iter()
                    .map(|child| word::decode(source, child, place.base))
                    .collect();
                push(node, words, place, script)?;
            }
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, node, place, script)?;
            }
            "pipeline" => stdin::read_pipeline(source, node, place, script)?,
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
    Some(())
}

fn push(node: Node<'_>, words: Vec<Word>, place: Place, script: &mut Script) -> Option<()> {
    let command = Command {
        words,
        range: (place.depth == 0).then(|| node.byte_range()),
        parent: place.parent,
    };
    let inner = nested::scripts(&command);
    let index = script.commands.len();
    script.commands.push(command);
    for (source, base) in inner {
        let inner_place = Place {
            base,
            parent: Some(index),
            depth: place.depth + 1,
        };
        read(&source, inner_place, script)?;
    }
    Some(())
}
