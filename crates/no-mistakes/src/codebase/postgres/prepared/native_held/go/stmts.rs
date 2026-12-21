//! Go statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::decls::{extract_select, extract_switch, extract_var_decl};
use super::exprs::{extract_assign, extract_expr_effects};
use super::{selector_call, GoCtx};
use tree_sitter::Node;

pub(super) fn extract_block(block: Node<'_>, ctx: &GoCtx<'_>) -> Vec<StmtIr> {
    let mut out = Vec::new();
    let mut cursor = block.walk();
    for child in block.named_children(&mut cursor) {
        if child.kind() == "statement_list" {
            out.extend(extract_block(child, ctx));
        } else {
            extract_stmt(child, ctx, &mut out);
        }
    }
    out
}

pub(super) fn extract_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => extract_assign_stmt(node, ctx, out),
        "var_declaration" => extract_var_decl(node, ctx, out),
        "defer_statement" => extract_defer_stmt(node, ctx, out),
        "expression_statement" | "send_statement" => {
            let target = if node.kind() == "expression_statement" {
                node.named_child(0)
            } else {
                Some(node)
            };
            if let Some(expr) = target {
                extract_expr_effects(expr, ctx, out);
            }
        }
        "if_statement" => extract_if(node, ctx, out),
        "for_statement" => extract_for(node, ctx, out),
        "expression_switch_statement" | "type_switch_statement" => extract_switch(node, ctx, out),
        "select_statement" => extract_select(node, ctx, out),
        "go_statement" => {
            if let Some(call) = node.named_child(0) {
                let mut arm = Vec::new();
                extract_expr_effects(call, ctx, &mut arm);
                out.push(StmtIr::Branch {
                    arms: vec![arm],
                    exhaustive: false,
                });
            }
        }
        "labeled_statement" => {
            if let Some(inner) = node
                .child_by_field_name("statement")
                .or_else(|| node.named_child(1))
            {
                extract_stmt(inner, ctx, out);
            }
        }
        "receive_statement" => {
            if let Some(rhs) = node.child_by_field_name("right") {
                extract_expr_effects(rhs, ctx, out);
            }
        }
        "statement_list" => out.extend(extract_block(node, ctx)),
        "block" => out.push(StmtIr::Block {
            body: extract_block(node, ctx),
            runs_defers: false,
            propagates_return: true,
        }),
        "return_statement" => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                extract_expr_effects(child, ctx, out);
            }
            out.push(StmtIr::Return);
        }
        "break_statement"
        | "continue_statement"
        | "fallthrough_statement"
        | "goto_statement"
        | "empty_statement"
        | "const_declaration"
        | "type_declaration" => {}
        _ => extract_expr_effects(node, ctx, out),
    }
}

fn extract_assign_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if let (Some(lhs), Some(rhs)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) {
        let target = first_ident(lhs, ctx);
        if let Some(expr) = rhs.named_child(0) {
            extract_assign(target, expr, None, ctx, out);
        }
    }
}

fn extract_defer_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(call) = node.named_child(0) {
        if let Some((recv, method)) = selector_call(call, ctx) {
            if matches!(method.as_str(), "Release" | "Close" | "Commit" | "Rollback") {
                out.push(StmtIr::DeferRelease {
                    handle: recv,
                    pool: None,
                });
            }
        }
    }
}

fn extract_if(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut scoped = Vec::new();
    let has_init = node.child_by_field_name("initializer").is_some();
    let dest: &mut Vec<StmtIr> = if has_init { &mut scoped } else { &mut *out };
    if let Some(init) = node.child_by_field_name("initializer") {
        extract_stmt(init, ctx, dest);
    }
    if let Some(cond) = node.child_by_field_name("condition") {
        extract_expr_effects(cond, ctx, dest);
    }
    let mut arms = Vec::new();
    if let Some(cons) = node.child_by_field_name("consequence") {
        arms.push(extract_block(cons, ctx));
    }
    let mut exhaustive = false;
    if let Some(alt) = node.child_by_field_name("alternative") {
        exhaustive = true;
        if alt.kind() == "block" {
            arms.push(extract_block(alt, ctx));
        } else {
            let mut arm = Vec::new();
            extract_stmt(alt, ctx, &mut arm);
            arms.push(arm);
        }
    }
    dest.push(StmtIr::Branch { arms, exhaustive });
    if has_init {
        out.push(StmtIr::Block {
            body: scoped,
            runs_defers: false,
            propagates_return: true,
        });
    }
}

fn extract_for(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut scope = Vec::new();
    let mut cond_stmts = Vec::new();
    let mut update_stmts = Vec::new();
    let mut has_init = false;
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        match child.kind() {
            "for_clause" => {
                if let Some(init) = child.child_by_field_name("initializer") {
                    has_init = true;
                    extract_stmt(init, ctx, &mut scope);
                }
                if let Some(cond) = child.child_by_field_name("condition") {
                    extract_expr_effects(cond, ctx, &mut cond_stmts);
                }
                if let Some(upd) = child.child_by_field_name("update") {
                    extract_stmt(upd, ctx, &mut update_stmts);
                }
            }
            "range_clause" => {
                if let Some(right) = child.child_by_field_name("right") {
                    extract_expr_effects(right, ctx, &mut scope);
                }
            }
            "block" => {}
            _ => extract_expr_effects(child, ctx, &mut cond_stmts),
        }
    }
    scope.extend(cond_stmts.clone());
    if let Some(body) = node.child_by_field_name("body") {
        let mut loop_body = cond_stmts;
        loop_body.extend(extract_block(body, ctx));
        loop_body.extend(update_stmts);
        scope.push(StmtIr::Loop { body: loop_body });
    }
    if has_init {
        out.push(StmtIr::Block {
            body: scope,
            runs_defers: false,
            propagates_return: true,
        });
    } else {
        out.extend(scope);
    }
}

fn first_ident(list: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    let first = list.named_child(0)?;
    (first.kind() == "identifier").then(|| {
        let name = ctx.text(first);
        (name != "_").then(|| name.to_owned())
    })?
}
