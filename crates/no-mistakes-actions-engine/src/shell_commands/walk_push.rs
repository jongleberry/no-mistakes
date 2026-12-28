//! Command construction and nested-output handling for the shell tree walk.

use super::{
    assignments, execution, nested, stdin, Command, PipelinePosition, Place, Script, Text, Unread,
    Word,
};
use crate::redirect_words::command_words;
use std::ops::Range;
use tree_sitter::Node;

pub(super) struct WalkCtx<'a> {
    pub(super) reads: &'a stdin::Reads,
    pub(super) source: &'a Text,
    pub(super) root: Node<'a>,
    pub(super) consumed: &'a mut Vec<Range<usize>>,
    pub(super) script: &'a mut Script,
}

pub(super) fn sets_ifs(source: &Text, node: Node<'_>) -> bool {
    node.kind() == "variable_assignment"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| &source.text[name.byte_range()] == "IFS")
}

pub(super) fn register_pipeline(source: &Text, pipeline: Node<'_>, script: &mut Script) {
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

pub(super) fn push(
    ctx: &mut WalkCtx<'_>,
    node: Node<'_>,
    nodes: &[Node<'_>],
    words: Vec<Word>,
    pending_unread: Vec<Text>,
    place: Place,
) {
    let already_consumed = ctx
        .consumed
        .iter()
        .any(|range| range.start <= node.start_byte() && node.end_byte() <= range.end);
    let mut saved_output = false;
    let prints_only = match stdin::printed_command(&words) {
        Some((printer, args)) => {
            saved_output = !already_consumed && ctx.reads.saved(ctx.source, ctx.root, node);
            already_consumed
                || stdin::printer_is_harmless(
                    ctx.source,
                    ctx.root,
                    node,
                    place.stdout_printed,
                    &printer,
                    args,
                )
        }
        None => false,
    };
    let environment = node
        .named_children(&mut node.walk())
        .filter(|child| child.kind() == "variable_assignment")
        .filter_map(|child| assignments::read_prefix(ctx.source, child, place.parent))
        .collect();
    let pipeline = words
        .first()
        .and_then(|word| ctx.script.pipeline_positions.get(&word.offset).copied())
        .or(place.pipeline);
    let (mut command_substitution, mut process_substitution, mut subshell) = (false, false, false);
    let mut nested_subshell_scope = None;
    let mut current = node;
    while let Some(parent) = current.parent() {
        if nested_subshell_scope.is_none() && execution::isolated(current, parent) {
            nested_subshell_scope = Some(mapped_scope(ctx.source, current.byte_range()));
        }
        match parent.kind() {
            "command_substitution" => command_substitution = true,
            "process_substitution" => process_substitution = true,
            "subshell" => {
                subshell = true;
                if nested_subshell_scope.is_none() {
                    nested_subshell_scope = Some(mapped_scope(ctx.source, parent.byte_range()));
                }
            }
            _ => {}
        }
        current = parent;
    }
    let in_command_substitution = place.command_substitution || command_substitution;
    let in_process_substitution = place.process_substitution || process_substitution;
    let in_subshell = place.subshell || subshell;
    let subshell_scope = nested_subshell_scope.or(place.subshell_scope);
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
        in_command_substitution,
        in_process_substitution,
        in_subshell,
        subshell_scope,
        pipeline,
        prints_only,
        saved_output,
    };
    let inner = nested::scripts(&command);
    let proc_output = stdin::process_substitutions(
        ctx.source,
        nodes,
        place.depth,
        place.ifs_modified,
        ctx.consumed,
    );
    let index = ctx.script.commands.len();
    ctx.script.commands.push(command);
    if !prints_only {
        for value in pending_unread {
            ctx.script.unread.push(Unread {
                value,
                parent: Some(index),
            });
        }
    }
    let inner_place = Place {
        parent: Some(index),
        depth: place.depth + 1,
        stdout_printed: stdin::stdout_is_just_printed(
            ctx.source,
            ctx.root,
            node,
            place.stdout_printed,
        ),
        pipeline,
        command_substitution: in_command_substitution,
        process_substitution: in_process_substitution,
        subshell: in_subshell,
        subshell_scope,
        ..place
    };
    for nested_source in inner {
        if nested_source.expanded_in_caller {
            ctx.script.unread_shell.push(Unread {
                value: nested_source.text.clone(),
                parent: Some(index),
            });
        }
        super::walk::read(nested_source.text, inner_place, ctx.script);
    }
    match proc_output {
        Some((stdin::StageOutput::Parsed(text), expanded_in_caller)) => {
            if expanded_in_caller {
                ctx.script.unread_shell.push(Unread {
                    value: text.clone(),
                    parent: Some(index),
                });
            }
            super::walk::read(text, inner_place, ctx.script);
        }
        Some((stdin::StageOutput::Unread(value), expanded_in_caller)) => {
            if expanded_in_caller {
                ctx.script.unread_shell.push(Unread {
                    value: value.clone(),
                    parent: Some(index),
                });
            }
            ctx.script.unread.push(Unread {
                value,
                parent: Some(index),
            });
        }
        Some((stdin::StageOutput::Suppressed | stdin::StageOutput::None, _)) | None => {}
    }
}

fn mapped_scope(source: &Text, range: Range<usize>) -> (usize, usize) {
    let start = source.offset(range.start);
    let end = if range.end == range.start {
        start
    } else {
        source.offset(range.end - 1) + 1
    };
    (start, end)
}
