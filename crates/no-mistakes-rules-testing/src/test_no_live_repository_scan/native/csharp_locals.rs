use super::csharp::{CsharpCtx, CsharpLocals};
use super::csharp_eval::{eval_expr, first_arg};
use super::PathKind;
use tree_sitter::Node;

pub(super) fn is_dir_info_type(raw: &str, has_io: bool) -> bool {
    let ty = raw.trim().trim_start_matches("global::");
    ty == "System.IO.DirectoryInfo" || (has_io && ty == "DirectoryInfo")
}

pub(super) fn is_dir_info_expr(expr: Node<'_>, ctx: &CsharpCtx<'_>, locals: &CsharpLocals) -> bool {
    match expr.kind() {
        "object_creation_expression" => expr
            .child_by_field_name("type")
            .and_then(|t| ctx.source.get(t.byte_range()))
            .is_some_and(|ty| is_dir_info_type(ty, ctx.has_io)),
        "identifier" => ctx
            .source
            .get(expr.byte_range())
            .is_some_and(|n| locals.dir_infos.contains(n)),
        "invocation_expression" => {
            let Some(func) = expr
                .child_by_field_name("function")
                .filter(|f| f.kind() == "member_access_expression")
            else {
                return false;
            };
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
            member == "CreateTempSubdirectory"
                && (recv == "System.IO.Directory" || (ctx.has_io && recv == "Directory"))
        }
        _ => false,
    }
}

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

pub(super) fn bind_locals(stmt: Node<'_>, ctx: &CsharpCtx<'_>, locals: &mut CsharpLocals) {
    let mut c = stmt.walk();
    for var_decl in stmt
        .named_children(&mut c)
        .filter(|n| n.kind() == "variable_declaration")
    {
        let decl_dir_info = var_decl
            .child_by_field_name("type")
            .and_then(|t| ctx.source.get(t.byte_range()))
            .is_some_and(|ty| is_dir_info_type(ty, ctx.has_io));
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
                let path = if decl_dir_info && val.kind() == "implicit_object_creation_expression" {
                    first_arg(val)
                        .map_or(PathKind::Unresolved, |a| eval_expr(a, ctx, &locals.paths))
                } else {
                    eval_expr(val, ctx, &locals.paths)
                };
                if decl_dir_info || is_dir_info_expr(val, ctx, locals) {
                    locals.dir_infos.insert(name.to_string());
                }
                locals.paths.insert(name.to_string(), path);
            }
        }
    }
}
