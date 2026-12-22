//! Swift control-statement and stored-property helpers for held-client analysis.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::extract_expr;
use super::stmts::extract_stmts;
use super::types::{extract_init_ctor_callee, is_pool_ctor_callee};
use super::{find_child, find_descendant, SwiftCtx};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) type SwiftProps = Vec<(String, Option<String>, Option<String>)>;

pub(super) fn walk_swift<'a>(
    node: Node<'a>,
    src: &[u8],
    props: &[(String, Option<String>, Option<String>)],
    imports: &mut BTreeSet<String>,
    top_props: &mut Vec<Node<'a>>,
    top_stmts: &mut Vec<Node<'a>>,
    fn_nodes: &mut Vec<(Node<'a>, SwiftProps)>,
) {
    let is_top = props.is_empty() && node.parent().is_some_and(|p| p.kind() == "source_file");
    match node.kind() {
        "import_declaration" => {
            if let Some(id) = find_descendant(node, "identifier") {
                imports.insert(id.utf8_text(src).unwrap_or("").to_owned());
            }
        }
        "property_declaration" if is_top => top_props.push(node),
        "class_declaration" => {
            let mut next_props = props.to_vec();
            next_props.extend(collect_stored_props(node, src));
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                walk_swift(
                    child,
                    src,
                    &next_props,
                    imports,
                    top_props,
                    top_stmts,
                    fn_nodes,
                );
            }
        }
        "function_declaration" | "init_declaration" | "deinit_declaration" => {
            fn_nodes.push((node, props.to_vec()));
        }
        "protocol_declaration" | "typealias_declaration" => {}
        _ if is_top => top_stmts.push(node),
        _ => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                walk_swift(child, src, props, imports, top_props, top_stmts, fn_nodes);
            }
        }
    }
}

pub(super) fn binding_kind(ty: Option<&str>, ctx: &SwiftCtx<'_>) -> BindingKind {
    ty.map_or(BindingKind::Unknown, |t| ctx.classify_type(t))
}

pub(super) fn collect_stored_props(decl: Node<'_>, src: &[u8]) -> SwiftProps {
    let Some(body) = find_child(decl, "class_body") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cur = body.walk();
    for child in body.named_children(&mut cur) {
        if child.kind() != "property_declaration" {
            continue;
        }
        let Some(name) = find_child(child, "pattern")
            .and_then(|p| find_descendant(p, "simple_identifier"))
            .and_then(|n| n.utf8_text(src).ok())
            .map(ToOwned::to_owned)
        else {
            continue;
        };
        let ty = find_descendant(child, "type_annotation")
            .and_then(|t| find_child(t, "user_type").or_else(|| t.named_child(0)))
            .and_then(|t| t.utf8_text(src).ok())
            .map(ToOwned::to_owned);
        let init_node = child.child_by_field_name("value").or_else(|| {
            let mut walk = child.walk();
            child.named_children(&mut walk).last().filter(|n| {
                !matches!(
                    n.kind(),
                    "pattern" | "type_annotation" | "value_binding_pattern"
                )
            })
        });
        let init_ctor = init_node.and_then(|n| extract_init_ctor_callee(n, src));
        out.push((name, ty, init_ctor));
    }
    out
}

pub(super) fn seed_stored_props(
    props: &[(String, Option<String>, Option<String>)],
    param_names: &BTreeSet<String>,
    ctx: &mut SwiftCtx<'_>,
    body: &mut Vec<StmtIr>,
) {
    for (pname, opt_ty, init_ctor) in props {
        let self_name = format!("self.{pname}");
        let shadowed = param_names.contains(pname);
        if init_ctor
            .as_deref()
            .is_some_and(|c| is_pool_ctor_callee(c, ctx))
            || opt_ty.as_deref().is_some_and(|t| ctx.is_pool_type(t))
        {
            body.push(StmtIr::OpaquePool {
                binding: self_name.clone(),
            });
            if !shadowed {
                ctx.stored_props.insert(pname.clone());
                body.push(StmtIr::Copy {
                    binding: pname.clone(),
                    source: self_name,
                });
            }
        } else if let Some(ty) = opt_ty {
            ctx.var_types.insert(self_name.clone(), ty.clone());
            if !shadowed {
                ctx.var_types.insert(pname.clone(), ty.clone());
                ctx.stored_props.insert(pname.clone());
            }
            if ctx.classify_type(ty) == BindingKind::NonPool {
                body.push(StmtIr::NonPool { binding: self_name });
                if !shadowed {
                    body.push(StmtIr::NonPool {
                        binding: pname.clone(),
                    });
                }
            }
        }
    }
}

pub(super) fn extract_guard(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let else_body = find_child(node, "statements");
    let else_id = else_body.map(|n| n.id());
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if Some(child.id()) != else_id {
            extract_expr(child, None, None, ctx, out);
        }
    }
    let mut else_arm = else_body.map(|s| extract_stmts(s, ctx)).unwrap_or_default();
    if !matches!(else_arm.last(), Some(StmtIr::Return)) {
        else_arm.push(StmtIr::Return);
    }
    out.push(StmtIr::Branch {
        arms: vec![else_arm],
        exhaustive: false,
    });
}

pub(super) fn extract_switch(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut arms = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "switch_entry" {
            let mut arm = Vec::new();
            let mut ecur = child.walk();
            for item in child.named_children(&mut ecur) {
                if item.kind() == "statements" {
                    arm.extend(extract_stmts(item, ctx));
                } else {
                    extract_expr(item, None, None, ctx, &mut arm);
                }
            }
            arms.push(arm);
        } else {
            extract_expr(child, None, None, ctx, out);
        }
    }
    out.push(StmtIr::Branch {
        exhaustive: !arms.is_empty(),
        arms,
    });
}

pub(super) fn extract_repeat_while(node: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    let body_stmts = find_child(node, "statements")
        .map(|s| extract_stmts(s, ctx))
        .unwrap_or_default();
    let mut cond_stmts = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() != "statements" {
            extract_expr(child, None, None, ctx, &mut cond_stmts);
        }
    }
    out.extend(body_stmts.iter().cloned().chain(cond_stmts.iter().cloned()));
    out.push(StmtIr::Loop {
        body: body_stmts.into_iter().chain(cond_stmts).collect(),
    });
}
