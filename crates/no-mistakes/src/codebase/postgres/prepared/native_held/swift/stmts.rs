//! Swift statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::extract_expr;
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

fn extract_stmt(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "property_declaration" => extract_property(node, ctx, out),
        "assignment" => extract_assignment(node, ctx, out),
        "defer_statement" => {
            for s in extract_stmts(node, ctx) {
                if let StmtIr::Release { handle, pool } = s {
                    out.push(StmtIr::DeferRelease { handle, pool });
                }
            }
        }
        "if_statement" => extract_if(node, ctx, out),
        "for_statement" | "while_statement" => {
            if let Some(body) = find_child(node, "statements") {
                out.push(StmtIr::Loop {
                    body: extract_stmts(body, ctx),
                });
            }
        }
        "do_statement" => {
            if let Some(body) = find_child(node, "statements") {
                out.push(StmtIr::Block {
                    body: extract_stmts(body, ctx),
                    runs_defers: true,
                });
            }
        }
        "control_transfer_statement" => out.push(StmtIr::Return),
        _ => extract_expr(node, None, None, ctx, out),
    }
}

fn extract_property(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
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
    }
}

fn extract_assignment(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let target = node
        .named_child(0)
        .and_then(|t| find_descendant(t, "simple_identifier"))
        .map(|n| ctx.text(n).to_owned());
    if let Some(val) = node.named_child(1) {
        extract_expr(val, target, None, ctx, out);
    }
}

fn extract_if(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut arms = Vec::new();
    let mut cur = node.walk();
    let blocks: Vec<_> = node
        .named_children(&mut cur)
        .filter(|c| matches!(c.kind(), "statements" | "if_statement"))
        .collect();
    for b in &blocks {
        if b.kind() == "statements" {
            arms.push(extract_stmts(*b, ctx));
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
