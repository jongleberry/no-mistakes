//! C# `try` statement lowering.
use super::super::model::{Handler, StmtIr};
use super::super::try_body::lower_try_body;
use super::stmts::{extract_block, extract_stmt};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_try(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let (body, end_can_throw) = extract_try_body(node, ctx);
    let mut handlers = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "catch_clause" {
            if let Some(block) = child.child_by_field_name("body") {
                handlers.push(Handler {
                    body: extract_block(block, ctx),
                    types: caught_types(child, ctx),
                    wider: Vec::new(),
                    filtered: find_child(child, "catch_filter_clause").is_some(),
                    takes_cancellation: false,
                });
            }
        }
    }
    let finally_body = find_child(node, "finally_clause")
        .and_then(|f| find_child(f, "block"))
        .map(|b| extract_block(b, ctx))
        .unwrap_or_default();
    if handlers.is_empty() && finally_body.is_empty() {
        out.push(StmtIr::Block {
            body,
            runs_defers: false,
            propagates_return: true,
        });
    } else {
        out.push(StmtIr::Try {
            body,
            runs_defers: false,
            handlers,
            end_can_throw,
            else_body: Vec::new(),
            finally_body,
        });
    }
}

/// The type that a `catch` clause names. `None` takes every type.
fn caught_types(clause: Node<'_>, ctx: &CsCtx<'_>) -> Option<Vec<String>> {
    let declaration = find_child(clause, "catch_declaration")?;
    let ty = ctx.text(declaration.child_by_field_name("type")?);
    (!matches!(ty, "Exception" | "System.Exception")).then(|| vec![ty.to_owned()])
}

/// Lowers the body of a `try` statement, and whether an error can leave the state from its end.
fn extract_try_body(node: Node<'_>, ctx: &mut CsCtx<'_>) -> (Vec<StmtIr>, bool) {
    let Some(block) = node.child_by_field_name("body") else {
        return (Vec::new(), true);
    };
    let mut cur = block.walk();
    lower_try_body(
        block.named_children(&mut cur),
        cannot_throw,
        |stmt, body| {
            extract_stmt(stmt, ctx, body);
        },
    )
}

fn cannot_throw(stmt: &Node<'_>) -> bool {
    match stmt.kind() {
        "comment" => true,
        "return_statement" => stmt
            .named_child(0)
            .is_none_or(|value| value.kind() == "identifier"),
        _ => false,
    }
}
