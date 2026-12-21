//! Go statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::{extract_assign, extract_call_expr, selector_call};
use super::GoCtx;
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

fn extract_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => {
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
        "var_declaration" => {
            let mut cur = node.walk();
            for spec in node.named_children(&mut cur) {
                if spec.kind() == "var_spec" {
                    let target = spec
                        .child_by_field_name("name")
                        .map(|n| ctx.text(n).to_owned());
                    let ty = spec.child_by_field_name("type").map(|t| ctx.text(t));
                    if let Some(val) = spec
                        .child_by_field_name("value")
                        .and_then(|v| v.named_child(0))
                    {
                        extract_assign(target, val, ty, ctx, out);
                    }
                }
            }
        }
        "defer_statement" => {
            if let Some(call) = node.named_child(0) {
                if let Some((recv, method)) = selector_call(call, ctx) {
                    if matches!(method.as_str(), "Release" | "Close") {
                        out.push(StmtIr::DeferRelease {
                            handle: recv,
                            pool: None,
                        });
                    }
                }
            }
        }
        "expression_statement" => {
            if let Some(expr) = node.named_child(0) {
                extract_call_expr(expr, None, ctx, out);
            }
        }
        "if_statement" => {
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
            out.push(StmtIr::Branch { arms, exhaustive });
        }
        "for_statement" => {
            if let Some(body) = node.child_by_field_name("body") {
                out.push(StmtIr::Loop {
                    body: extract_block(body, ctx),
                });
            }
        }
        "block" => out.push(StmtIr::Block {
            body: extract_block(node, ctx),
            runs_defers: false,
        }),
        "return_statement" => out.push(StmtIr::Return),
        _ => {}
    }
}

fn first_ident(list: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    let first = list.named_child(0)?;
    (first.kind() == "identifier").then(|| {
        let name = ctx.text(first);
        (name != "_").then(|| name.to_owned())
    })?
}
