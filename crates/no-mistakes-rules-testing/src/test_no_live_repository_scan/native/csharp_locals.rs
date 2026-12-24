use super::csharp::{CsharpCtx, CsharpLocals};
use super::csharp_eval::{eval_expr, first_arg};
use super::PathKind;
use tree_sitter::Node;

pub(super) fn is_dir_info_expr(expr: Node<'_>, ctx: &CsharpCtx<'_>, locals: &CsharpLocals) -> bool {
    match expr.kind() {
        "object_creation_expression" => expr
            .child_by_field_name("type")
            .and_then(|t| ctx.source.get(t.byte_range()))
            .is_some_and(|ty| ctx.own.is_system_io_type(ty, "DirectoryInfo")),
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
                .unwrap_or("");
            let member = func
                .child_by_field_name("name")
                .and_then(|n| ctx.source.get(n.byte_range()))
                .unwrap_or("")
                .trim();
            member == "CreateTempSubdirectory"
                && ctx.own.is_system_io(recv, "Directory", expr.start_byte())
        }
        _ => false,
    }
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
            .is_some_and(|ty| ctx.own.is_system_io_type(ty, "DirectoryInfo"));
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
