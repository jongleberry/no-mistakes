//! Go path, selector, and assignment-statement helpers.
use super::super::model::{FuncIr, StmtIr};
use super::captures::mark_stored_expr;
use super::decls::extract_declaration;
use super::exprs::{extract_assign, extract_expr_effects};
use super::names::{hide, hide_all};
use super::scopes::declared_names;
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
    call_args(args)
        .into_iter()
        .map(|arg| selector_path(arg, ctx))
        .collect()
}

pub(super) fn call_args(args: Node<'_>) -> Vec<Node<'_>> {
    non_comment_children(args)
}

pub(super) fn non_comment_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cur = node.walk();
    node.named_children(&mut cur)
        .filter(|child| child.kind() != "comment")
        .collect()
}

/// Records the named arguments of a Go call that is not emitted as `StmtIr::Call`.
pub(super) fn push_handoff(arg_names: Vec<Option<String>>, out: &mut Vec<StmtIr>) {
    let args: Vec<String> = arg_names.into_iter().flatten().collect();
    if !args.is_empty() {
        out.push(StmtIr::Handoff { args });
    }
}

pub(super) fn extract_assign_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let (Some(lhs), Some(rhs)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) else {
        return;
    };
    let (lhs_nodes, rhs_nodes) = (named_children(lhs), named_children(rhs));
    let new = declared_names(node, ctx);
    let targets = lhs_nodes.iter().map(|&n| ident_target(n, ctx));
    if let [expr] = rhs_nodes[..] {
        let target = targets.take(1).flatten().next();
        if let Some(name) = target.as_ref().filter(|name| new.contains(name)) {
            let binding = hide(name, node, false, out);
            extract_declaration(Some(binding), expr, None, ctx, out);
        } else {
            extract_assign(target.clone(), expr, None, ctx, out);
            if lhs_nodes
                .first()
                .is_some_and(|lhs| lhs.kind() != "identifier")
            {
                mark_stored_expr(expr, ctx, out);
            }
        }
        let others = new.into_iter().filter(|name| target.as_ref() != Some(name));
        hide_all(others, node, false, out);
    } else {
        // Go evaluates every value before it assigns the first one.
        let mut copies = Vec::new();
        for (idx, ((&lhs_node, target), &expr)) in
            lhs_nodes.iter().zip(targets).zip(&rhs_nodes).enumerate()
        {
            let value = target.map(|name| {
                let source = format!("<value:{idx}>");
                out.push(StmtIr::Hide {
                    binding: source.clone(),
                    outer: None,
                    keeps_pools: false,
                });
                let declares = new.contains(&name);
                let binding = if declares {
                    hide(&name, node, false, &mut copies)
                } else {
                    name
                };
                copies.push(StmtIr::Copy {
                    binding: binding.clone(),
                    source: source.clone(),
                });
                copies.extend(declares.then(|| StmtIr::Declare {
                    binding,
                    source: Some(source.clone()),
                }));
                source
            });
            extract_declaration(value, expr, None, ctx, out);
            if lhs_node.kind() != "identifier" {
                mark_stored_expr(expr, ctx, out);
            }
        }
        out.extend(copies);
    }
    for &node in &lhs_nodes {
        if node.kind() != "identifier" {
            extract_expr_effects(node, ctx, out);
        }
    }
}

pub(super) fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) fn ident_target(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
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
