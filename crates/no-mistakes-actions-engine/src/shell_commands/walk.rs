//! Tree walk that populates `Script` with commands, comments, and unread
//! nested or shell-fed text.

use super::{nested, stdin, word, Command, Place, Script, Text, Unread, Word};
use crate::redirect_words::command_words;
use std::ops::Range;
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
    let reads = stdin::Reads::default();
    let mut ifs_modified = place.ifs_modified;
    let mut consumed: Vec<Range<usize>> = Vec::new();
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
                let (words, unread) =
                    word::decode_command(source, &nodes, place.depth, cmd_ifs, &mut consumed);
                let mut ctx = WalkCtx {
                    source,
                    root,
                    reads: &reads,
                    consumed: &mut consumed,
                    script,
                };
                push(&mut ctx, node, &nodes, words, unread, cmd_place);
            }
            "array" if place.arrays => {
                let nodes: Vec<_> = node.named_children(&mut node.walk()).collect();
                let words = nodes
                    .iter()
                    .map(|child| word::decode(source, *child))
                    .collect();
                let mut ctx = WalkCtx {
                    source,
                    root,
                    reads: &reads,
                    consumed: &mut consumed,
                    script,
                };
                push(&mut ctx, node, &nodes, words, Vec::new(), current_place);
            }
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, root, node, current_place, &mut consumed, script);
            }
            "pipeline" => {
                stdin::read_pipeline(source, root, node, current_place, &mut consumed, script);
            }
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
}

struct WalkCtx<'a> {
    reads: &'a stdin::Reads,
    source: &'a Text,
    root: Node<'a>,
    consumed: &'a mut Vec<Range<usize>>,
    script: &'a mut Script,
}

fn sets_ifs(source: &Text, node: Node<'_>) -> bool {
    node.kind() == "variable_assignment"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| &source.text[name.byte_range()] == "IFS")
}

fn push(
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
        .any(|r| r.start <= node.start_byte() && node.end_byte() <= r.end);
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
    let command = Command {
        words,
        range: (place.depth == 0).then(|| node.byte_range()),
        parent: place.parent,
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
        ..place
    };
    for nested_source in inner {
        read(nested_source, inner_place, ctx.script);
    }
    match proc_output {
        Some(stdin::StageOutput::Parsed(text)) => read(text, inner_place, ctx.script),
        Some(stdin::StageOutput::Unread(value)) => ctx.script.unread.push(Unread {
            value,
            parent: Some(index),
        }),
        Some(stdin::StageOutput::Suppressed | stdin::StageOutput::None) | None => {}
    }
}
