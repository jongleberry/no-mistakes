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
    let mut ifs_modified = place.ifs_modified;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let current_place = Place {
            ifs_modified,
            ..place
        };
        match node.kind() {
            "comment" if place.depth == 0 => script.comments.push(node.byte_range()),
            "variable_assignment"
                if sets_ifs(source, node)
                    && node.parent().is_none_or(|p| p.kind() != "command") =>
            {
                ifs_modified = true;
            }
            "command" => {
                let cmd_ifs = ifs_modified
                    || node
                        .named_children(&mut node.walk())
                        .any(|child| sets_ifs(source, child));
                let cmd_place = Place {
                    ifs_modified: cmd_ifs,
                    ..place
                };
                let nodes = command_words(node);
                let (words, unread) = word::decode_command(source, &nodes, place.depth, cmd_ifs);
                push(source, node, &nodes, words, unread, cmd_place, script);
            }
            "array" if place.arrays => {
                let nodes: Vec<_> = node.named_children(&mut node.walk()).collect();
                let words = nodes
                    .iter()
                    .map(|child| word::decode(source, *child))
                    .collect();
                push(
                    source,
                    node,
                    &nodes,
                    words,
                    Vec::new(),
                    current_place,
                    script,
                );
            }
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, node, current_place, script);
            }
            "pipeline" => stdin::read_pipeline(source, node, current_place, script),
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
}

fn sets_ifs(source: &Text, node: Node<'_>) -> bool {
    node.kind() == "variable_assignment"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| &source.text[name.byte_range()] == "IFS")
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
    let proc_output = stdin::process_substitutions(source, nodes, place.depth, place.ifs_modified);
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
    match proc_output {
        Some(stdin::StageOutput::Parsed(text)) => read(text, inner_place, script),
        Some(stdin::StageOutput::Unread(value)) => script.unread.push(Unread {
            value,
            parent: Some(index),
        }),
        Some(stdin::StageOutput::Suppressed | stdin::StageOutput::None) | None => {}
    }
}
