//! Tree walk that populates `Script` with commands, assignments, comments,
//! shell-fed text, and text that stays unread.

use super::walk_push;
use super::{assignments, env_writes, stdin, word, Place, Script, Text, Unread};
use crate::redirect_words::command_words;
use std::ops::Range;
use tree_sitter::Node;

pub struct FunctionDefinition {
    pub name: String,
    /// End of the definition command in the top-level script.
    pub end: usize,
}

/// Read text that a command runs, keeping it for text matching when that fails.
pub(super) fn read(source: Text, place: Place, script: &mut Script) {
    match super::parse::tree(&source.text).filter(|_| place.depth <= 8) {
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
            "variable_name" | "word"
                if node
                    .parent()
                    .is_some_and(|p| p.kind() == "declaration_command") =>
            {
                if let Some(change) = assignments::bare(source, node, place.parent) {
                    script.assignments.push(change);
                }
            }
            "variable_assignment" => {
                if walk_push::sets_ifs(source, node)
                    && node
                        .parent()
                        .is_none_or(|parent| parent.kind() != "command")
                {
                    ifs_modified = true;
                }
                if let Some(assignment) = assignments::read(source, node, place.parent) {
                    script.assignments.push(assignment);
                }
            }
            "function_definition" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let name = word::decode(source, name);
                    if name.literal {
                        let end = source.offset(node.end_byte().saturating_sub(1)) + 1;
                        script.functions.push(super::FunctionDefinition {
                            name: name.text().to_owned(),
                            end,
                        });
                    }
                }
            }
            "for_statement" => {
                if let Some(assignment) =
                    assignments::read_loop_variable(source, node, place.parent)
                {
                    script.assignments.push(assignment);
                }
            }
            "command" => {
                let cmd_ifs = ifs_modified
                    || node
                        .named_children(&mut node.walk())
                        .any(|child| walk_push::sets_ifs(source, child));
                let cmd_place = Place {
                    ifs_modified: cmd_ifs,
                    ..place
                };
                let nodes = command_words(node);
                let (words, unread) =
                    word::decode_command(source, &nodes, place.depth, cmd_ifs, &mut consumed);
                let mut ctx = walk_push::WalkCtx {
                    source,
                    root,
                    reads: &reads,
                    consumed: &mut consumed,
                    script,
                };
                walk_push::push(&mut ctx, node, &nodes, words, unread, cmd_place);
            }
            "array" if place.arrays => {
                let nodes: Vec<_> = node.named_children(&mut node.walk()).collect();
                let words = nodes
                    .iter()
                    .map(|child| word::decode(source, *child))
                    .collect();
                let mut ctx = walk_push::WalkCtx {
                    source,
                    root,
                    reads: &reads,
                    consumed: &mut consumed,
                    script,
                };
                walk_push::push(&mut ctx, node, &nodes, words, Vec::new(), current_place);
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
                let nodes: Vec<_> = node.named_children(&mut node.walk()).collect();
                let mut ctx = walk_push::WalkCtx {
                    source,
                    root,
                    reads: &reads,
                    consumed: &mut consumed,
                    script,
                };
                walk_push::push(&mut ctx, node, &nodes, words, Vec::new(), current_place);
            }
            "redirected_statement" => env_writes::read_redirected(source, node, script),
            "heredoc_redirect" | "herestring_redirect" => {
                stdin::read_redirect(source, root, node, current_place, &mut consumed, script);
            }
            "pipeline" => {
                walk_push::register_pipeline(source, node, script);
                stdin::read_pipeline(source, root, node, current_place, &mut consumed, script);
            }
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
}
