//! C# control-statement and type-field helpers for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::extract_expr;
use super::stmts::{extract_block, extract_stmt, extract_stmt_or_block};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn seed_type_fields(
    fields: &[(String, String)],
    param_names: &std::collections::BTreeSet<String>,
    ctx: &mut CsCtx<'_>,
    body: &mut Vec<StmtIr>,
) {
    for (fname, fty) in fields {
        let this_name = format!("this.{fname}");
        ctx.var_types.insert(this_name.clone(), fty.clone());
        let shadowed = param_names.contains(fname);
        if !shadowed {
            ctx.var_types.insert(fname.clone(), fty.clone());
            ctx.field_names.insert(fname.clone());
        }
        if ctx.is_pool_type(fty) {
            body.push(StmtIr::OpaquePool {
                binding: this_name.clone(),
            });
            if !shadowed {
                body.push(StmtIr::Copy {
                    binding: fname.clone(),
                    source: this_name,
                });
            }
        } else {
            body.push(StmtIr::NonPool { binding: this_name });
            if !shadowed {
                body.push(StmtIr::NonPool {
                    binding: fname.clone(),
                });
            }
        }
    }
}

pub(super) fn collect_type_fields(decl: Node<'_>, src: &[u8]) -> Vec<(String, String)> {
    let Some(body) = decl
        .child_by_field_name("body")
        .or_else(|| find_child(decl, "declaration_list"))
    else {
        return Vec::new();
    };
    let mut fields = Vec::new();
    let mut cur = body.walk();
    for member in body.named_children(&mut cur) {
        match member.kind() {
            "field_declaration" => {
                if let Some(vdecl) = find_child(member, "variable_declaration") {
                    let Some(ty) = vdecl
                        .child_by_field_name("type")
                        .and_then(|t| t.utf8_text(src).ok())
                    else {
                        continue;
                    };
                    let mut vcur = vdecl.walk();
                    for child in vdecl.named_children(&mut vcur) {
                        if child.kind() == "variable_declarator" {
                            if let Some(name) = child
                                .child_by_field_name("name")
                                .and_then(|n| n.utf8_text(src).ok())
                            {
                                fields.push((name.to_owned(), ty.to_owned()));
                            }
                        }
                    }
                }
            }
            "property_declaration" => {
                if let (Some(ty), Some(name)) = (
                    member
                        .child_by_field_name("type")
                        .and_then(|t| t.utf8_text(src).ok()),
                    member
                        .child_by_field_name("name")
                        .and_then(|n| n.utf8_text(src).ok()),
                ) {
                    fields.push((name.to_owned(), ty.to_owned()));
                }
            }
            _ => {}
        }
    }
    fields
}

pub(super) fn extract_switch(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(val) = node.child_by_field_name("value") {
        extract_expr(val, None, false, None, ctx, out);
    }
    let Some(body) = node
        .child_by_field_name("body")
        .or_else(|| find_child(node, "switch_body"))
    else {
        return;
    };
    let mut arms = Vec::new();
    let mut exhaustive = false;
    let mut cur = body.walk();
    for section in body.named_children(&mut cur) {
        if section.kind() != "switch_section" {
            continue;
        }
        let mut arm = Vec::new();
        let mut scur = section.walk();
        for child in section.named_children(&mut scur) {
            match child.kind() {
                "default_switch_label" => exhaustive = true,
                "case_switch_label" | "case_pattern_switch_label" => {
                    extract_expr(child, None, false, None, ctx, &mut arm);
                }
                _ => extract_stmt(child, ctx, &mut arm),
            }
        }
        arms.push(arm);
    }
    out.push(StmtIr::Branch { arms, exhaustive });
}

pub(super) fn extract_do(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let body_stmts = node
        .child_by_field_name("body")
        .map(|b| extract_stmt_or_block(b, ctx))
        .unwrap_or_default();
    let mut cond_stmts = Vec::new();
    if let Some(cond) = node.child_by_field_name("condition") {
        extract_expr(cond, None, false, None, ctx, &mut cond_stmts);
    }
    out.extend(body_stmts.clone());
    out.extend(cond_stmts.clone());
    let mut loop_body = body_stmts;
    loop_body.extend(cond_stmts);
    out.push(StmtIr::Loop { body: loop_body });
}

pub(super) fn extract_lock(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let body_node = node.child_by_field_name("body").or_else(|| {
        u32::try_from(node.named_child_count().checked_sub(1)?)
            .ok()
            .and_then(|i| node.named_child(i))
    });
    let body_id = body_node.map(|b| b.id());
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if Some(child.id()) != body_id {
            extract_expr(child, None, false, None, ctx, out);
        }
    }
    if let Some(body) = body_node {
        out.push(StmtIr::Block {
            body: extract_stmt_or_block(body, ctx),
            runs_defers: false,
            propagates_return: true,
        });
    }
}

pub(super) fn extract_try(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let body = node
        .child_by_field_name("body")
        .map(|b| extract_block(b, ctx))
        .unwrap_or_default();
    let mut handlers = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "catch_clause" {
            if let Some(block) = child
                .child_by_field_name("body")
                .or_else(|| find_child(child, "block"))
            {
                handlers.push(extract_block(block, ctx));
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
            handlers,
            else_body: Vec::new(),
            finally_body,
        });
    }
}
