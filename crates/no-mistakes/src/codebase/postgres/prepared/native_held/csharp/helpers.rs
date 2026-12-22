//! Helper utilities for C# AST unwrapping and call inspection.
use super::super::model::{push_binding_fallback, BindingKind, StmtIr};
use super::exprs::extract_expr;
use super::types::is_pool_builder_ctor;
use super::CsCtx;
use tree_sitter::Node;

pub(super) fn extract_var_decl(
    decl: Node<'_>,
    scoped: bool,
    ctx: &mut CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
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
        if let Some(t) = ty.as_ref().filter(|t| t.as_str() != "var") {
            ctx.var_types.insert(name.clone(), t.clone());
        }
        let init = find_child(child, "equals_value_clause")
            .and_then(|e| e.named_child(0))
            .or_else(|| child.named_child(1));
        if let Some(init) = init {
            if ty.as_deref() == Some("var") {
                if let Some(builder_ty) = is_pool_builder_ctor(init, ctx) {
                    ctx.var_types.insert(name.clone(), builder_ty.to_owned());
                }
            }
            extract_expr(init, Some(name), scoped, ty.as_deref(), ctx, out);
        } else {
            push_binding_fallback(Some(name), binding_kind(ty.as_deref(), ctx), out);
        }
    }
}

pub(super) fn binding_kind(ty: Option<&str>, ctx: &CsCtx<'_>) -> BindingKind {
    match ty.map(str::trim) {
        None | Some("var") => BindingKind::Unknown,
        Some(t) => ctx.classify_type(t),
    }
}

pub(super) fn member_path(node: Node<'_>, ctx: &CsCtx<'_>) -> Option<String> {
    match node.kind() {
        "identifier" => Some(ctx.text(node).to_owned()),
        "this" | "this_expression" => Some("this".to_owned()),
        "member_access_expression" => {
            let base = member_path(node.child_by_field_name("expression")?, ctx)?;
            let name = ctx.text(node.child_by_field_name("name")?);
            Some(format!("{base}.{name}"))
        }
        _ => None,
    }
}

pub(super) fn unwrap_await<'a>(node: Node<'a>, ctx: &CsCtx<'_>) -> Node<'a> {
    unwrap_await_status(node, ctx).0
}

pub(super) fn unwrap_await_status<'a>(mut node: Node<'a>, ctx: &CsCtx<'_>) -> (Node<'a>, bool) {
    let mut awaited = false;
    loop {
        if node.kind() == "await_expression" {
            awaited = true;
            if let Some(inner) = node.named_child(0) {
                node = inner;
                continue;
            }
        }
        if node.kind() == "parenthesized_expression" {
            if let Some(inner) = node.named_child(0) {
                node = inner;
                continue;
            }
        }
        if node.kind() == "invocation_expression" {
            if let Some(func) = node.child_by_field_name("function") {
                if func.kind() == "member_access_expression" {
                    let is_cfg = func
                        .child_by_field_name("name")
                        .is_some_and(|n| ctx.text(n) == "ConfigureAwait");
                    if is_cfg {
                        if let Some(inner) = func.child_by_field_name("expression") {
                            node = inner;
                            continue;
                        }
                    }
                }
            }
        }
        break;
    }
    (node, awaited)
}

pub(super) fn member_call(call: Node<'_>, ctx: &CsCtx<'_>) -> Option<(String, String)> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "member_access_expression" {
        return None;
    }
    let expr = func.child_by_field_name("expression")?;
    let name = func.child_by_field_name("name")?;
    let recv = if let Some(path) = member_path(expr, ctx) {
        path
    } else {
        is_pool_builder_ctor(expr, ctx)?.to_owned()
    };
    Some((recv, ctx.text(name).to_owned()))
}

pub(super) fn sync_this_field(name: String, ctx: &CsCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(bare) = name.strip_prefix("this.") {
        if ctx.field_names.contains(bare) {
            out.push(StmtIr::Copy {
                binding: bare.to_owned(),
                source: name,
            });
        }
    } else if ctx.field_names.contains(&name) {
        out.push(StmtIr::Copy {
            binding: format!("this.{name}"),
            source: name,
        });
    }
}

pub(super) fn has_top_level_statement(root: Node<'_>) -> bool {
    let mut cur = root.walk();
    let found = root
        .named_children(&mut cur)
        .any(|child| child.kind() == "global_statement");
    found
}

pub(super) fn find_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cur = node.walk();
    let found = node.named_children(&mut cur).find(|c| c.kind() == kind);
    found
}

pub(super) fn extract_acquire_decl<'a>(
    decl: Node<'a>,
    ctx: &CsCtx<'_>,
) -> Option<(String, String, usize, String, Node<'a>)> {
    let declarator = find_child(decl, "variable_declarator")?;
    let name = ctx.text(declarator.child_by_field_name("name")?).to_owned();
    let init = find_child(declarator, "equals_value_clause")
        .and_then(|e| e.named_child(0))
        .or_else(|| declarator.named_child(1))?;
    let call = unwrap_await(init, ctx);
    let (recv, method) = member_call(call, ctx)?;
    matches!(method.as_str(), "OpenConnectionAsync" | "OpenConnection").then(|| {
        (
            name,
            recv.clone(),
            call.start_position().row + 1,
            format!("{recv}.{method}"),
            call,
        )
    })
}

pub(super) fn cs_args(call: Node<'_>, ctx: &CsCtx<'_>) -> Vec<Option<String>> {
    let Some(list) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cur = list.walk();
    list.named_children(&mut cur)
        .map(|arg| {
            let inner = if arg.kind() == "argument" {
                arg.named_child(0)?
            } else {
                arg
            };
            member_path(inner, ctx)
        })
        .collect()
}
