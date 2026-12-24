//! Swift `do`/`catch` lowering.
use super::super::model::{Handler, StmtIr};
use super::helpers::extract_scope;
use super::stmts::extract_stmts;
use super::{find_child, SwiftCtx};
use tree_sitter::Node;

pub(super) fn extract_do(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let body = find_child(node, "statements")
        .map(|s| extract_stmts(s, ctx))
        .unwrap_or_default();
    let mut handlers = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "catch_block" {
            let body = find_child(child, "statements")
                .map(|s| extract_scope(s, ctx))
                .unwrap_or_default();
            handlers.push(Handler {
                body,
                types: caught_types(child, ctx),
                filtered: find_child(child, "where_clause").is_some(),
                takes_cancellation: false,
            });
        }
    }
    if handlers.is_empty() {
        out.push(StmtIr::Block {
            body,
            runs_defers: true,
            propagates_return: true,
        });
    } else {
        out.push(StmtIr::Try {
            body,
            runs_defers: true,
            handlers,
            end_can_throw: false,
            else_body: Vec::new(),
            finally_body: Vec::new(),
        });
    }
}

/// The type or pattern that a `catch` clause names. `None` takes every error: no pattern,
/// `let error` or `_`.
fn caught_types(clause: Node<'_>, ctx: &SwiftCtx<'_>) -> Option<Vec<String>> {
    let pattern = clause.child_by_field_name("error")?;
    let mut cursor = pattern.walk();
    let parts: Vec<_> = pattern.named_children(&mut cursor).collect();
    let kinds: Vec<_> = parts.iter().map(Node::kind).collect();
    match kinds[..] {
        ["wildcard_pattern"] | ["value_binding_pattern", "simple_identifier"] => None,
        [.., "user_type"] => Some(vec![ctx.text(*parts.last()?).to_owned()]),
        _ => Some(vec![ctx.text(pattern).to_owned()]),
    }
}
