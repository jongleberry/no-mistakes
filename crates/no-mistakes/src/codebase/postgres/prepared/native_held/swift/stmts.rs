//! Swift statement lowering for held-client analysis.
use super::super::model::{push_binding_fallback, StmtIr};
use super::control::{binding_kind, extract_guard, extract_repeat_while, extract_switch};
use super::exprs::{extract_expr, nav_path};
use super::helpers::extract_scope;
use super::{find_child, find_descendant, SwiftCtx};
use tree_sitter::Node;

pub(super) fn extract_stmts(container: Node<'_>, ctx: &mut SwiftCtx<'_>) -> Vec<StmtIr> {
    let mut out = Vec::new();
    let mut cur = container.walk();
    for child in container.named_children(&mut cur) {
        if child.kind() == "statements" {
            out.extend(extract_stmts(child, ctx));
        } else {
            extract_stmt(child, ctx, &mut out);
        }
    }
    out
}

pub(super) fn extract_stmt_pub(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    extract_stmt(node, ctx, out);
}

fn extract_stmt(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "property_declaration" => extract_property(node, ctx, out),
        "assignment" => extract_assignment(node, ctx, out),
        "if_statement" => extract_if(node, ctx, out),
        "guard_statement" => extract_guard(node, ctx, out),
        "switch_statement" => extract_switch(node, ctx, out),
        "repeat_while_statement" => extract_repeat_while(node, ctx, out),
        "for_statement" => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                if !matches!(child.kind(), "statements" | "pattern") {
                    extract_expr(child, None, None, ctx, out);
                }
            }
            if let Some(body) = find_child(node, "statements") {
                let mut body = extract_scope(body, ctx);
                if find_child(node, "try_operator").is_some() {
                    body.insert(0, StmtIr::MayThrow);
                }
                out.push(StmtIr::Loop { body });
            }
        }
        "while_statement" => {
            let mut cond_stmts = Vec::new();
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                if child.kind() != "statements" {
                    extract_expr(child, None, None, ctx, &mut cond_stmts);
                }
            }
            out.extend(cond_stmts.clone());
            if let Some(body) = find_child(node, "statements") {
                let mut loop_body = cond_stmts;
                loop_body.extend(extract_scope(body, ctx));
                out.push(StmtIr::Loop { body: loop_body });
            }
        }
        "do_statement" => extract_do(node, ctx, out),
        "control_transfer_statement" => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                extract_expr(child, None, None, ctx, out);
            }
            let txt = ctx.text(node).trim_start();
            if txt.starts_with("throw") {
                out.extend([StmtIr::MayThrow, StmtIr::Return]);
            } else if txt.starts_with("return") {
                out.push(StmtIr::Return);
            }
        }
        _ => extract_expr(node, None, None, ctx, out),
    }
}

fn extract_do(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let body = find_child(node, "statements")
        .map(|s| extract_stmts(s, ctx))
        .unwrap_or_default();
    let mut handlers = Vec::new();
    let mut catches_all = false;
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "catch_block" {
            let hbody = find_child(child, "statements")
                .map(|s| extract_scope(s, ctx))
                .unwrap_or_default();
            handlers.push(hbody);
            catches_all |= child.child_by_field_name("error").is_none()
                && find_child(child, "where_clause").is_none();
        }
    }
    let do_block = StmtIr::Block {
        body,
        runs_defers: true,
        propagates_return: true,
    };
    if handlers.is_empty() {
        out.push(do_block);
    } else {
        out.push(StmtIr::Try {
            body: vec![do_block],
            handlers,
            catches_all,
            end_can_throw: false,
            else_body: Vec::new(),
            finally_body: Vec::new(),
        });
    }
}

pub(super) fn extract_property(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let binding = find_child(node, "pattern")
        .and_then(|p| find_descendant(p, "simple_identifier"))
        .map(|n| ctx.text(n).to_owned());
    let ty = find_descendant(node, "type_annotation")
        .and_then(|t| find_child(t, "user_type").or_else(|| t.named_child(0)))
        .map(|t| ctx.text(t).to_owned());
    if let (Some(b), Some(t)) = (&binding, &ty) {
        ctx.var_types.insert(b.clone(), t.clone());
    }
    let val = node.child_by_field_name("value").or_else(|| {
        let mut cur = node.walk();
        let last = node.named_children(&mut cur).last();
        last.filter(|n| {
            !matches!(
                n.kind(),
                "pattern" | "type_annotation" | "value_binding_pattern"
            )
        })
    });
    if let Some(val) = val {
        extract_expr(val, binding, ty.as_deref(), ctx, out);
    } else {
        push_binding_fallback(binding, binding_kind(ty.as_deref(), ctx), out);
    }
}

fn extract_assignment(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let lhs = node.named_child(0).map(|t| {
        if t.kind() == "directly_assignable_expression" {
            t.named_child(0).unwrap_or(t)
        } else {
            t
        }
    });
    let target = lhs.and_then(|t| nav_path(t, ctx));
    if let Some(val) = node.named_child(1) {
        extract_expr(val, target.clone(), None, ctx, out);
    }
    if let Some(name) = target {
        if let Some(bare) = name.strip_prefix("self.") {
            if ctx.stored_props.contains(bare) {
                out.push(StmtIr::Copy {
                    binding: bare.to_owned(),
                    source: name,
                });
            }
        } else if ctx.stored_props.contains(&name) {
            out.push(StmtIr::Copy {
                binding: format!("self.{name}"),
                source: name,
            });
        }
    }
}

fn extract_if(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut arms = Vec::new();
    let mut blocks = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if matches!(child.kind(), "statements" | "if_statement") {
            blocks.push(child);
        } else {
            extract_expr(child, None, None, ctx, out);
        }
    }
    for b in &blocks {
        if b.kind() == "statements" {
            arms.push(extract_scope(*b, ctx));
        } else {
            let mut nested = Vec::new();
            extract_stmt(*b, ctx, &mut nested);
            arms.push(nested);
        }
    }
    out.push(StmtIr::Branch {
        exhaustive: blocks.len() >= 2,
        arms,
    });
}
