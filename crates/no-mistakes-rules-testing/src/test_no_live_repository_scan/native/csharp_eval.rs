use super::csharp::CsharpCtx;
use super::{classify_literal, extend, PathKind};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn has_system_io_using(root: Node<'_>, source: &str) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "using_directive" {
            let text = source.get(node.byte_range()).unwrap_or("");
            if text.contains("System.IO") {
                return true;
            }
        }
        let mut c = node.walk();
        stack.extend(node.named_children(&mut c));
    }
    false
}

pub(super) fn bind_locals(
    stmt: Node<'_>,
    ctx: &CsharpCtx<'_>,
    locals: &mut HashMap<String, PathKind>,
) {
    let mut c = stmt.walk();
    for var_decl in stmt
        .named_children(&mut c)
        .filter(|n| n.kind() == "variable_declaration")
    {
        let mut vc = var_decl.walk();
        for d in var_decl
            .named_children(&mut vc)
            .filter(|n| n.kind() == "variable_declarator")
        {
            let val = d.child_by_field_name("value").or_else(|| {
                let mut dc = d.walk();
                let found = d
                    .children(&mut dc)
                    .find(|t| t.kind() == "=")
                    .and_then(|eq| eq.next_named_sibling());
                found
            });
            if let (Some(name), Some(val)) = (
                d.child_by_field_name("name")
                    .and_then(|n| ctx.source.get(n.byte_range())),
                val,
            ) {
                locals.insert(name.to_string(), eval_expr(val, ctx, locals));
            }
        }
    }
}

pub(super) fn eval_expr(
    expr: Node<'_>,
    ctx: &CsharpCtx<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    match expr.kind() {
        "string_literal" | "verbatim_string_literal" => classify_literal(
            ctx.source
                .get(expr.byte_range())
                .unwrap_or("")
                .trim_start_matches('@')
                .trim_matches('"'),
            ctx.dirs,
        ),
        "identifier" => ctx
            .source
            .get(expr.byte_range())
            .and_then(|n| locals.get(n).copied())
            .unwrap_or(PathKind::Unresolved),
        "member_access_expression" => {
            let text = ctx
                .source
                .get(expr.byte_range())
                .unwrap_or("")
                .trim()
                .replace("global::", "");
            match text.as_str() {
                "Environment.CurrentDirectory" | "System.Environment.CurrentDirectory" => {
                    PathKind::Root("Environment.CurrentDirectory", 0)
                }
                "AppContext.BaseDirectory" | "System.AppContext.BaseDirectory" => {
                    PathKind::Root("AppContext.BaseDirectory", 0)
                }
                _ if expr
                    .child_by_field_name("name")
                    .and_then(|n| ctx.source.get(n.byte_range()))
                    == Some("FullName") =>
                {
                    expr.child_by_field_name("expression")
                        .map_or(PathKind::Unresolved, |r| eval_expr(r, ctx, locals))
                }
                _ => PathKind::Unresolved,
            }
        }
        "invocation_expression" => eval_invocation(expr, ctx, locals),
        _ => PathKind::Unresolved,
    }
}

fn eval_invocation(
    expr: Node<'_>,
    ctx: &CsharpCtx<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let Some(func) = expr.child_by_field_name("function") else {
        return PathKind::Unresolved;
    };
    if func.kind() == "identifier" {
        return ctx
            .source
            .get(func.byte_range())
            .and_then(|n| ctx.helpers.get(n).copied())
            .unwrap_or(PathKind::Unresolved);
    }
    if func.kind() == "member_access_expression" {
        let recv = func
            .child_by_field_name("expression")
            .and_then(|r| ctx.source.get(r.byte_range()))
            .unwrap_or("")
            .trim();
        let member = func
            .child_by_field_name("name")
            .and_then(|n| ctx.source.get(n.byte_range()))
            .unwrap_or("")
            .trim();
        let path = recv == "System.IO.Path" || (ctx.has_io && recv == "Path");
        let directory = recv == "System.IO.Directory" || (ctx.has_io && recv == "Directory");
        if path && member == "Combine" {
            return eval_combine(&all_args(expr), ctx, locals);
        }
        return match member {
            "CreateTempSubdirectory" if directory => PathKind::OwnedTemp(0),
            "GetCurrentDirectory" if directory => {
                PathKind::Root("Directory.GetCurrentDirectory", 0)
            }
            "GetTempPath" if path => PathKind::Root("Path.GetTempPath", 0),
            _ => PathKind::Unresolved,
        };
    }
    PathKind::Unresolved
}

fn eval_combine(
    args: &[Node<'_>],
    ctx: &CsharpCtx<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let Some(first) = args.first() else {
        return PathKind::Unresolved;
    };
    let mut cur = eval_expr(*first, ctx, locals);
    for part in &args[1..] {
        let pt = ctx.source.get(part.byte_range()).unwrap_or("");
        if (pt.contains("Guid.NewGuid(") || pt.contains("GetRandomFileName("))
            && matches!(cur, PathKind::Root("Path.GetTempPath", 0))
        {
            cur = PathKind::OwnedTemp(0);
        } else if matches!(part.kind(), "string_literal" | "verbatim_string_literal") {
            cur = extend(cur, pt.trim_start_matches('@').trim_matches('"'), ctx.dirs);
        } else {
            return PathKind::Unresolved;
        }
    }
    cur
}

pub(super) fn first_arg(node: Node<'_>) -> Option<Node<'_>> {
    all_args(node).into_iter().next()
}

fn all_args(node: Node<'_>) -> Vec<Node<'_>> {
    let Some(args) = node.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut c = args.walk();
    args.named_children(&mut c)
        .filter_map(|a| {
            if a.kind() == "argument" {
                a.named_child(0)
            } else {
                Some(a)
            }
        })
        .collect()
}
