use super::{
    assignments, env_writes, execution, nested, read, stdin, word, Command, PipelinePosition,
    Place, Script, Text, Word,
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
            "redirected_statement" => env_writes::read_redirected(source, node, script),
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, node, place, script);
            }
            "pipeline" => {
                register_pipeline(source, node, script);
                stdin::read_pipeline(source, node, place, script);
            }
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
}

fn register_pipeline(source: &Text, pipeline: Node<'_>, script: &mut Script) {
    let end = source.offset(pipeline.end_byte().saturating_sub(1)) + 1;
    let position = PipelinePosition { end };
    let mut pending = vec![pipeline];
    while let Some(node) = pending.pop() {
        if node.kind() == "command" {
            if let Some(first) = command_words(node).first() {
                script
                    .pipeline_positions
                    .insert(source.offset(first.start_byte()), position);
            }
        }
        pending.extend(node.named_children(&mut node.walk()));
    }
}

fn push(source: &Text, node: Node<'_>, words: Vec<Word>, place: Place, script: &mut Script) {
    let environment = node
        .named_children(&mut node.walk())
        .filter(|child| child.kind() == "variable_assignment")
        .filter_map(|child| assignments::read_prefix(source, child, place.parent))
        .collect();
    let pipeline = words
        .first()
        .and_then(|word| script.pipeline_positions.get(&word.offset).copied())
        .or(place.pipeline);
    let command = Command {
        words,
        array_literal: node.kind() == "array",
        environment,
        definitely_runs: execution::definitely_runs(node),
        failure_may_be_tolerated: execution::failure_may_be_tolerated(node),
        backgrounded: execution::backgrounded(node),
        and_dependencies: execution::and_dependencies(node),
        range: (place.depth == 0).then(|| node.byte_range()),
        parent: place.parent,
        pipeline,
    };
    let inner = nested::scripts(&command);
    let index = script.commands.len();
    script.commands.push(command);
    for source in inner {
        let inner_place = Place {
            parent: Some(index),
            depth: place.depth + 1,
            pipeline,
            ..place
        };
        read(source, inner_place, script);
    }
}
