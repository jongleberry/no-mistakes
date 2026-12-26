use super::{
    assignments, execution, nested, read, stdin, word, Command, Place, Script, Text, Word,
};
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::Node;

pub(super) fn walk(source: &Text, root: Node<'_>, place: Place, script: &mut Script) {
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
            "unset_command" => {
                let mut words = Vec::new();
                if let Some(keyword) = node.child(0) {
                    words.push(word::decode(source, keyword));
                }
                words.extend(
                    node.named_children(&mut node.walk())
                        .map(|child| word::decode(source, child)),
                );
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
        backgrounded: execution::backgrounded(node),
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
