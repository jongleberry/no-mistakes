//! Go path, selector, and assignment-statement helpers.
use super::super::model::{FuncIr, StmtIr};
use super::exprs::{extract_assign, extract_expr_effects};
use super::{extract_func_with_name, GoCtx};
use tree_sitter::Node;

pub(super) fn default_go_pkg_name(path: &str) -> &str {
    let mut parts = path.rsplit('/');
    let Some(last) = parts.next() else {
        return path;
    };
    let is_major_ver =
        last.len() >= 2 && last.starts_with('v') && last[1..].bytes().all(|b| b.is_ascii_digit());
    if is_major_ver {
        parts.next().unwrap_or(last)
    } else {
        last
    }
}

pub(super) fn selector_path(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    if node.kind() == "identifier" {
        return Some(ctx.text(node).to_owned());
    }
    if node.kind() == "selector_expression" {
        let base = selector_path(node.child_by_field_name("operand")?, ctx)?;
        let field = ctx.text(node.child_by_field_name("field")?);
        return Some(format!("{base}.{field}"));
    }
    None
}

pub(super) fn selector_call(call: Node<'_>, ctx: &GoCtx<'_>) -> Option<(String, String)> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "selector_expression" {
        return None;
    }
    let operand = selector_path(func.child_by_field_name("operand")?, ctx)?;
    let field = ctx.text(func.child_by_field_name("field")?).to_owned();
    Some((operand, field))
}

pub(super) fn lower_arg_effects(call: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .filter(|arg| selector_path(*arg, ctx).is_none())
        .for_each(|arg| extract_expr_effects(arg, ctx, out));
}

pub(super) fn call_arg_names(call: Node<'_>, ctx: &GoCtx<'_>) -> Vec<Option<String>> {
    let Some(args) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .map(|arg| selector_path(arg, ctx))
        .collect()
}

pub(super) fn extract_assign_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let (Some(lhs), Some(rhs)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) else {
        return;
    };
    let mut lcur = lhs.walk();
    let lhs_nodes: Vec<_> = lhs.named_children(&mut lcur).collect();
    let mut rcur = rhs.walk();
    let rhs_nodes: Vec<_> = rhs.named_children(&mut rcur).collect();
    for (idx, &expr) in rhs_nodes.iter().enumerate() {
        let target = lhs_nodes.get(idx).and_then(|&n| ident_target(n, ctx));
        extract_assign(target, expr, None, ctx, out);
    }
    for &node in &lhs_nodes {
        if node.kind() != "identifier" {
            extract_expr_effects(node, ctx, out);
        }
    }
}

pub(super) fn extract_defer_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(call) = node.named_child(0) {
        lower_arg_effects(call, ctx, out);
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

fn ident_target(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    (node.kind() == "identifier").then(|| {
        let name = ctx.text(node);
        (name != "_").then(|| name.to_owned())
    })?
}

pub(super) fn collect_var_func_literals(root: Node<'_>, ctx: &GoCtx<'_>, funcs: &mut Vec<FuncIr>) {
    let mut cur = root.walk();
    for child in root.named_children(&mut cur) {
        if child.kind() != "var_declaration" {
            continue;
        }
        let mut stack = vec![child];
        while let Some(node) = stack.pop() {
            if node.kind() == "func_literal" {
                let is_iife = node.parent().is_some_and(|p| {
                    p.kind() == "call_expression" && p.child_by_field_name("function") == Some(node)
                });
                if !is_iife {
                    let name = format!("<var_func:{}>", node.start_position().row + 1);
                    if let Some(func) = extract_func_with_name(name, node, ctx) {
                        funcs.push(func);
                    }
                }
                continue;
            }
            let mut w = node.walk();
            for c in node.named_children(&mut w) {
                stack.push(c);
            }
        }
    }
}
