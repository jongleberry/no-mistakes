//! C# statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::super::null_check::push_branch;
use super::super::try_body::lower_try_body;
use super::control::{extract_do, extract_lock, extract_switch, extract_try};
use super::exprs::extract_expr;
use super::helpers::extract_var_decl;
use super::types::null_check;
use super::using_stmt::{extract_fallback_stmt, extract_using};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_block(block: Node<'_>, ctx: &mut CsCtx<'_>) -> Vec<StmtIr> {
    let mut out = Vec::new();
    let mut cur = block.walk();
    for child in block.named_children(&mut cur) {
        extract_stmt(child, ctx, &mut out);
    }
    out
}

/// Lowers the body of a `try` statement, and whether an error can leave the state from its end.
pub(super) fn extract_try_body(node: Node<'_>, ctx: &mut CsCtx<'_>) -> (Vec<StmtIr>, bool) {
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

pub(super) fn extract_stmt(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "local_declaration_statement" => {
            let trimmed = ctx.text(node).trim_start();
            let scoped = trimmed.starts_with("using ") || trimmed.starts_with("await using ");
            if let Some(decl) = find_child(node, "variable_declaration") {
                extract_var_decl(decl, scoped, ctx, out);
            }
        }
        "using_statement" => extract_using(node, ctx, out),
        "expression_statement" => {
            if let Some(expr) = node.named_child(0) {
                extract_expr(expr, None, false, None, ctx, out);
            }
        }
        "if_statement" => extract_if(node, ctx, out),
        "for_statement" => extract_for(node, ctx, out),
        "foreach_statement" => {
            if let Some(right) = node.child_by_field_name("right") {
                extract_expr(right, None, false, None, ctx, out);
            }
            if let Some(body) = node.child_by_field_name("body") {
                out.push(StmtIr::Loop {
                    body: extract_stmt_or_block(body, ctx),
                });
            }
        }
        "while_statement" => extract_while(node, ctx, out),
        "switch_statement" => extract_switch(node, ctx, out),
        "do_statement" => extract_do(node, ctx, out),
        "lock_statement" => extract_lock(node, ctx, out),
        "try_statement" => extract_try(node, ctx, out),
        "block" => out.push(StmtIr::Block {
            body: extract_block(node, ctx),
            runs_defers: false,
            propagates_return: true,
        }),
        "return_statement" | "throw_statement" => {
            if let Some(expr) = node.named_child(0) {
                extract_expr(expr, None, false, None, ctx, out);
            }
            out.push(match node.kind() {
                "throw_statement" => StmtIr::Throw,
                _ => StmtIr::Return,
            });
        }
        _ => extract_fallback_stmt(node, ctx, out),
    }
}

fn extract_if(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(cond) = node.child_by_field_name("condition") {
        extract_expr(cond, None, false, None, ctx, out);
    }
    let mut arms = Vec::new();
    if let Some(cons) = node.child_by_field_name("consequence") {
        arms.push(extract_stmt_or_block(cons, ctx));
    }
    let exhaustive = node.child_by_field_name("alternative").is_some();
    if let Some(alt) = node.child_by_field_name("alternative") {
        arms.push(extract_stmt_or_block(alt, ctx));
    }
    push_branch(null_check(node, ctx), arms, exhaustive, out);
}

fn extract_while(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut cond_stmts = Vec::new();
    if let Some(cond) = node.child_by_field_name("condition") {
        extract_expr(cond, None, false, None, ctx, &mut cond_stmts);
    }
    out.extend(cond_stmts.clone());
    if let Some(body) = node.child_by_field_name("body") {
        let mut loop_body = cond_stmts;
        loop_body.extend(extract_stmt_or_block(body, ctx));
        out.push(StmtIr::Loop { body: loop_body });
    }
}

fn extract_for(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut scope = Vec::new();
    if let Some(init) = node.child_by_field_name("initializer") {
        if init.kind() == "variable_declaration" {
            extract_var_decl(init, false, ctx, &mut scope);
        } else {
            extract_expr(init, None, false, None, ctx, &mut scope);
        }
    }
    let mut cond_stmts = Vec::new();
    if let Some(cond) = node.child_by_field_name("condition") {
        extract_expr(cond, None, false, None, ctx, &mut cond_stmts);
    }
    scope.extend(cond_stmts.clone());
    if let Some(body) = node.child_by_field_name("body") {
        let mut loop_body = cond_stmts;
        loop_body.extend(extract_stmt_or_block(body, ctx));
        if let Some(upd) = node.child_by_field_name("update") {
            extract_expr(upd, None, false, None, ctx, &mut loop_body);
        }
        scope.push(StmtIr::Loop { body: loop_body });
    }
    out.push(StmtIr::Block {
        body: scope,
        runs_defers: false,
        propagates_return: true,
    });
}

pub(super) fn extract_stmt_or_block(node: Node<'_>, ctx: &mut CsCtx<'_>) -> Vec<StmtIr> {
    if node.kind() == "block" {
        return extract_block(node, ctx);
    }
    let mut out = Vec::new();
    extract_stmt(node, ctx, &mut out);
    out
}
