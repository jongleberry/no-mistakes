//! C# statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::{extract_acquire_decl, extract_expr};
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

fn extract_stmt(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "local_declaration_statement" => {
            let trimmed = ctx.text(node).trim_start();
            let scoped = trimmed.starts_with("using ") || trimmed.starts_with("await using ");
            if let Some(decl) = find_child(node, "variable_declaration") {
                extract_var_decl(decl, scoped, ctx, out);
            }
        }
        "using_statement" => {
            let body_stmts = node
                .child_by_field_name("body")
                .or_else(|| {
                    let mut cur = node.walk();
                    let last = node.named_children(&mut cur).last();
                    last
                })
                .map(|b| extract_stmt_or_block(b, ctx))
                .unwrap_or_default();
            if let Some(decl) = find_child(node, "variable_declaration") {
                if let Some((binding, pool, line, callee)) = extract_acquire_decl(decl, ctx) {
                    out.push(StmtIr::ScopedAcquire {
                        line,
                        callee,
                        pool,
                        binding: Some(binding),
                        body: body_stmts,
                    });
                    return;
                }
            }
            out.push(StmtIr::Block {
                body: body_stmts,
                runs_defers: false,
            });
        }
        "expression_statement" => {
            if let Some(expr) = node.named_child(0) {
                extract_expr(expr, None, false, None, ctx, out);
            }
        }
        "if_statement" => {
            let mut arms = Vec::new();
            if let Some(cons) = node.child_by_field_name("consequence") {
                arms.push(extract_stmt_or_block(cons, ctx));
            }
            let exhaustive = node.child_by_field_name("alternative").is_some();
            if let Some(alt) = node.child_by_field_name("alternative") {
                arms.push(extract_stmt_or_block(alt, ctx));
            }
            out.push(StmtIr::Branch { arms, exhaustive });
        }
        "for_statement" | "foreach_statement" | "while_statement" => {
            if let Some(body) = node.child_by_field_name("body") {
                out.push(StmtIr::Loop {
                    body: extract_stmt_or_block(body, ctx),
                });
            }
        }
        "try_statement" => {
            let body = node
                .child_by_field_name("body")
                .map(|b| extract_block(b, ctx))
                .unwrap_or_default();
            let finally_body = find_child(node, "finally_clause")
                .and_then(|f| find_child(f, "block"))
                .map(|b| extract_block(b, ctx))
                .unwrap_or_default();
            if finally_body.is_empty() {
                out.push(StmtIr::Block {
                    body,
                    runs_defers: false,
                });
            } else {
                out.push(StmtIr::TryFinally { body, finally_body });
            }
        }
        "block" => out.push(StmtIr::Block {
            body: extract_block(node, ctx),
            runs_defers: false,
        }),
        "return_statement" | "throw_statement" => out.push(StmtIr::Return),
        _ => {}
    }
}

fn extract_stmt_or_block(node: Node<'_>, ctx: &mut CsCtx<'_>) -> Vec<StmtIr> {
    if node.kind() == "block" {
        extract_block(node, ctx)
    } else {
        let mut out = Vec::new();
        extract_stmt(node, ctx, &mut out);
        out
    }
}

fn extract_var_decl(decl: Node<'_>, scoped: bool, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let ty = decl
        .child_by_field_name("type")
        .map(|t| ctx.text(t).to_owned());
    let mut cur = decl.walk();
    for child in decl.named_children(&mut cur) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name) = child
            .child_by_field_name("name")
            .map(|n| ctx.text(n).to_owned())
        else {
            continue;
        };
        if let Some(t) = &ty {
            if t != "var" {
                ctx.var_types.insert(name.clone(), t.clone());
            }
        }
        let init = find_child(child, "equals_value_clause")
            .and_then(|e| e.named_child(0))
            .or_else(|| child.named_child(1));
        if let Some(init) = init {
            extract_expr(init, Some(name), scoped, ty.as_deref(), ctx, out);
        }
    }
}
