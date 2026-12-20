use super::csharp::CsharpCtx;
use super::csharp_locals::is_dir_info_type;
use super::{classify_literal, extend, PathKind};
use std::collections::HashMap;
use tree_sitter::Node;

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
        "object_creation_expression" => expr
            .child_by_field_name("type")
            .and_then(|t| ctx.source.get(t.byte_range()))
            .filter(|ty| is_dir_info_type(ty, ctx.has_io))
            .and_then(|_| first_arg(expr))
            .map_or(PathKind::Unresolved, |arg| eval_expr(arg, ctx, locals)),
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
            .trim()
            .trim_start_matches("global::");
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
    let Some(args) = node.child_by_field_name("arguments").or_else(|| {
        let mut c = node.walk();
        let found = node
            .named_children(&mut c)
            .find(|n| n.kind() == "argument_list");
        found
    }) else {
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
