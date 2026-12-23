//! Shared Swift AST query and top-level lowering helpers.
use super::super::model::StmtIr;
use super::stmts::{self, extract_stmts};
use super::types::call_arg_nodes;
use super::SwiftCtx;
use tree_sitter::Node;

pub(crate) fn find_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cur = node.walk();
    let found = node.named_children(&mut cur).find(|c| c.kind() == kind);
    found
}

pub(crate) fn find_descendant<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut stack = vec![node];
    while let Some(cur_node) = stack.pop() {
        if cur_node.kind() == kind {
            return Some(cur_node);
        }
        let base = stack.len();
        let mut cur = cur_node.walk();
        stack.extend(cur_node.named_children(&mut cur));
        stack[base..].reverse();
    }
    None
}

pub(super) fn find_call_closure(expr: Node<'_>) -> Option<Node<'_>> {
    fn unwrap(n: Node<'_>) -> Option<Node<'_>> {
        match n.kind() {
            "lambda_literal" => Some(n),
            "annotated_lambda" => find_child(n, "lambda_literal"),
            _ => None,
        }
    }
    find_child(expr, "call_suffix")
        .and_then(|s| {
            find_child(s, "lambda_literal")
                .or_else(|| find_child(s, "annotated_lambda").and_then(unwrap))
        })
        .or_else(|| call_arg_nodes(expr).into_iter().find_map(unwrap))
}

pub(super) fn lower_top_items(
    items: Vec<Node<'_>>,
    ctx: &mut SwiftCtx<'_>,
) -> (Vec<StmtIr>, Vec<StmtIr>) {
    let (mut init, mut body) = (Vec::new(), Vec::new());
    for item in items {
        if item.kind() == "property_declaration" {
            let mut tmp = Vec::new();
            stmts::extract_property(item, ctx, &mut tmp);
            init.extend(
                tmp.iter()
                    .filter(|s| {
                        matches!(
                            s,
                            StmtIr::NewPool { .. }
                                | StmtIr::OpaquePool { .. }
                                | StmtIr::NonPool { .. }
                                | StmtIr::Copy { .. }
                        )
                    })
                    .cloned(),
            );
            body.extend(tmp);
        } else {
            stmts::extract_stmt_pub(item, ctx, &mut body);
        }
    }
    (init, body)
}

fn note_try(node: Node<'_>, ctx: &mut SwiftCtx<'_>) {
    if let Some(operator) = find_child(node, "try_operator") {
        ctx.in_try = ctx.text(operator) == "try";
    }
}

/// Removes `try` and `await`, and notes whether an error inside leaves the expression.
pub(super) fn unwrap_swift<'a>(mut node: Node<'a>, ctx: &mut SwiftCtx<'_>) -> Node<'a> {
    // The grammar puts `try` on the first call of a chain, but it covers the whole chain.
    let mut head = node;
    while matches!(head.kind(), "call_expression" | "navigation_expression") {
        let Some(first) = head.named_child(0) else {
            break;
        };
        head = first;
    }
    note_try(head, ctx);
    while matches!(node.kind(), "try_expression" | "await_expression") {
        note_try(node, ctx);
        let mut cur = node.walk();
        let Some(inner) = node.named_children(&mut cur).last() else {
            break;
        };
        node = inner;
    }
    node
}

pub(super) fn extract_lambda(
    lam: Node<'_>,
    ctx: &mut SwiftCtx<'_>,
) -> (Option<String>, Vec<StmtIr>) {
    let binding = find_child(lam, "lambda_function_type")
        .or_else(|| find_child(lam, "lambda_function_type_parameters"))
        .or_else(|| find_child(lam, "lambda_parameter"))
        .and_then(|p| find_descendant(p, "simple_identifier"))
        .map(|n| ctx.text(n).to_owned());
    let outer_try = std::mem::take(&mut ctx.in_try);
    let body = extract_stmts(find_child(lam, "statements").unwrap_or(lam), ctx);
    ctx.in_try = outer_try;
    (binding, body)
}

/// Lowers a braced body. Its `defer` bodies run when it exits.
pub(super) fn extract_scope(container: Node<'_>, ctx: &mut SwiftCtx<'_>) -> Vec<StmtIr> {
    let body = extract_stmts(container, ctx);
    if !body.iter().any(|s| matches!(s, StmtIr::Defer { .. })) {
        return body;
    }
    vec![StmtIr::Block {
        body,
        runs_defers: true,
        propagates_return: true,
    }]
}

/// Whether a `catch` clause takes every error: no `where`, and no pattern, `let error` or `_`.
pub(super) fn catches_everything(clause: Node<'_>) -> bool {
    if find_child(clause, "where_clause").is_some() {
        return false;
    }
    let Some(pattern) = clause.child_by_field_name("error") else {
        return true;
    };
    let mut cursor = pattern.walk();
    let parts: Vec<_> = pattern
        .named_children(&mut cursor)
        .map(|n| n.kind())
        .collect();
    matches!(
        parts[..],
        ["wildcard_pattern"] | ["value_binding_pattern", "simple_identifier"]
    )
}
