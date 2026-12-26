//! Go closure captures and field or composite-literal stores that may release a connection.
use super::super::model::StmtIr;
use super::exprs::extract_expr_effects;
use super::paths::{named_children, non_comment_children, selector_path};
use super::scopes::declared_names;
use super::GoCtx;
use std::collections::BTreeSet;
use tree_sitter::Node;

/// Marks a checked-out variable or path stored into a field or composite literal.
pub(super) fn mark_stored_expr(mut expr: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    loop {
        let next = match expr.kind() {
            "parenthesized_expression" => expr.named_child(0),
            "unary_expression"
                if expr
                    .child_by_field_name("operator")
                    .is_some_and(|op| ctx.text(op) == "&") =>
            {
                expr.child_by_field_name("operand")
            }
            _ => break,
        };
        let Some(child) = next else { return };
        expr = child;
    }
    if let Some(handle) = selector_path(expr, ctx) {
        out.push(StmtIr::Escaped { handle });
    }
}

/// Lowers the entries of a Go composite literal, marking values stored in it.
pub(super) fn extract_literal_value(body: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    for entry in non_comment_children(body) {
        match entry.kind() {
            "keyed_element" => {
                let parts = non_comment_children(entry);
                if let Some(&key) = parts.first() {
                    extract_expr_effects(key, ctx, out);
                }
                if let Some(val) = parts
                    .get(1)
                    .and_then(|&elem| non_comment_children(elem).first().copied())
                {
                    mark_stored_expr(val, ctx, out);
                    extract_expr_effects(val, ctx, out);
                }
            }
            "literal_element" => {
                if let Some(&val) = non_comment_children(entry).first() {
                    mark_stored_expr(val, ctx, out);
                    extract_expr_effects(val, ctx, out);
                }
            }
            _ => extract_expr_effects(entry, ctx, out),
        }
    }
}

/// Marks outer variables that an uncalled function literal may release or hand off.
pub(super) fn mark_captured_releases(literal: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut found = BTreeSet::new();
    walk_capture(literal, &BTreeSet::new(), ctx, &mut found);
    for handle in found {
        out.push(StmtIr::Escaped { handle });
    }
}

fn walk_capture(
    node: Node<'_>,
    shadowed: &BTreeSet<String>,
    ctx: &GoCtx<'_>,
    found: &mut BTreeSet<String>,
) {
    match node.kind() {
        "func_literal" => {
            let mut local = shadowed.clone();
            for field in ["parameters", "result"] {
                if let Some(list) = node.child_by_field_name(field) {
                    insert_param_names(list, ctx, &mut local);
                }
            }
            if let Some(body) = node.child_by_field_name("body") {
                walk_capture(body, &local, ctx, found);
            }
        }
        "block" | "statement_list" | "if_statement" | "for_statement" | "communication_case" => {
            let mut local = shadowed.clone();
            for child in named_children(node) {
                walk_stmt(child, &mut local, ctx, found);
            }
        }
        "identifier" => {
            let name = ctx.text(node);
            if name != "_" && !shadowed.contains(name) && capture_may_release(node, ctx) {
                found.insert(name.to_owned());
            }
        }
        _ => {
            for child in named_children(node) {
                walk_capture(child, shadowed, ctx, found);
            }
        }
    }
}

fn walk_stmt(
    stmt: Node<'_>,
    local: &mut BTreeSet<String>,
    ctx: &GoCtx<'_>,
    found: &mut BTreeSet<String>,
) {
    match stmt.kind() {
        "short_var_declaration" | "range_clause" | "receive_statement" => {
            if let Some(right) = stmt.child_by_field_name("right") {
                walk_capture(right, local, ctx, found);
            }
            local.extend(declared_names(stmt, ctx));
        }
        "var_declaration" | "var_spec_list" => {
            for spec in named_children(stmt) {
                walk_stmt(spec, local, ctx, found);
            }
        }
        "var_spec" => {
            if let Some(value) = stmt.child_by_field_name("value") {
                walk_capture(value, local, ctx, found);
            }
            insert_field_names(stmt, ctx, local);
        }
        _ => walk_capture(stmt, local, ctx, found),
    }
}

fn insert_param_names(node: Node<'_>, ctx: &GoCtx<'_>, names: &mut BTreeSet<String>) {
    for child in named_children(node) {
        if matches!(
            child.kind(),
            "parameter_declaration" | "variadic_parameter_declaration"
        ) {
            insert_field_names(child, ctx, names);
        }
    }
}

fn insert_field_names(node: Node<'_>, ctx: &GoCtx<'_>, names: &mut BTreeSet<String>) {
    let mut cursor = node.walk();
    for name in node.children_by_field_name("name", &mut cursor) {
        let text = ctx.text(name);
        if text != "_" {
            names.insert(text.to_owned());
        }
    }
}

fn capture_may_release(node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        "selector_expression" => {
            let field = parent
                .child_by_field_name("field")
                .map_or("", |f| ctx.text(f));
            parent.child_by_field_name("operand") == Some(node)
                && matches!(
                    field,
                    "Release" | "Close" | "Commit" | "Rollback" | "Hijack"
                )
        }
        "binary_expression"
        | "type_identifier"
        | "qualified_type"
        | "parameter_declaration"
        | "variadic_parameter_declaration"
        | "var_spec"
        | "label_name"
        | "field_declaration" => false,
        "literal_element" => !parent.parent().is_some_and(|gp| {
            gp.kind() == "keyed_element" && non_comment_children(gp).first() == Some(&parent)
        }),
        "expression_list" => {
            let Some(gp) = parent
                .parent()
                .filter(|gp| matches!(gp.kind(), "assignment_statement" | "short_var_declaration"))
            else {
                return true;
            };
            let Some(lhs) = gp.child_by_field_name("left").filter(|lhs| *lhs != parent) else {
                return false;
            };
            let idx = named_children(parent).iter().position(|n| *n == node);
            idx.and_then(|i| named_children(lhs).get(i).copied())
                .is_none_or(|t| t.kind() != "identifier" || ctx.text(t) != "_")
        }
        _ => true,
    }
}
