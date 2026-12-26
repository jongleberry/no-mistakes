//! Tree walk that populates `Script` with commands, comments, and unread
//! nested or shell-fed text.

use super::{nested, stdin, word, Command, Place, Script, Text, Unread, Word};
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::{Node, Parser, Tree};

pub(super) fn tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(source, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// Read text that a command runs, keeping it for text matching when that fails.
pub(super) fn read(source: Text, place: Place, script: &mut Script) {
    match tree(&source.text).filter(|_| place.depth <= 8) {
        Some(tree) => walk(&source, tree.root_node(), place, script),
        None => script.unread.push(Unread {
            value: source,
            parent: place.parent,
        }),
    }
}

pub(super) fn walk(source: &Text, root: Node<'_>, place: Place, script: &mut Script) {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "comment" if place.depth == 0 => script.comments.push(node.byte_range()),
            "command" => {
                let nodes = command_words(node);
                let (words, unread) = word::decode_command(source, &nodes, place.depth);
                push(source, node, &nodes, words, unread, place, script);
            }
            "array" if place.arrays => {
                let nodes: Vec<_> = node.named_children(&mut node.walk()).collect();
                let words = nodes
                    .iter()
                    .map(|child| word::decode(source, *child))
                    .collect();
                push(source, node, &nodes, words, Vec::new(), place, script);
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

fn push(
    source: &Text,
    node: Node<'_>,
    nodes: &[Node<'_>],
    words: Vec<Word>,
    pending_unread: Vec<Text>,
    place: Place,
    script: &mut Script,
) {
    let command = Command {
        words,
        range: (place.depth == 0).then(|| node.byte_range()),
        parent: place.parent,
    };
    let prints = command.prints_arguments();
    let inner = nested::scripts(&command);
    let proc_outputs = stdin::process_substitutions(source, nodes, &command.words, place.depth);
    let index = script.commands.len();
    script.commands.push(command);
    if !prints {
        for value in pending_unread {
            script.unread.push(Unread {
                value,
                parent: Some(index),
            });
        }
    }
    let inner_place = Place {
        parent: Some(index),
        depth: place.depth + 1,
        ..place
    };
    for nested_source in inner {
        read(nested_source, inner_place, script);
    }
    for output in proc_outputs {
        match output {
            stdin::StageOutput::Parsed(text) => read(text, inner_place, script),
            stdin::StageOutput::Unread(value) => script.unread.push(Unread {
                value,
                parent: Some(index),
            }),
            stdin::StageOutput::Suppressed | stdin::StageOutput::None => {}
        }
    }
}
