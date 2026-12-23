//! Go calls whose receiver is computed, such as `getPool().Exec(ctx, sql)`.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::extract_expr_effects;
use super::paths::{selector_call, selector_path};
use super::{types, GoCtx};
use tree_sitter::Node;

/// Records what each function and method in the file returns. Methods are keyed as `.name`.
pub(super) fn collect_results(root: Node<'_>, ctx: &mut GoCtx<'_>) {
    let mut cursor = root.walk();
    for func in root.named_children(&mut cursor) {
        let key = match (func.kind(), func.child_by_field_name("name")) {
            ("function_declaration", Some(name)) => ctx.text(name).to_owned(),
            ("method_declaration", Some(name)) => format!(".{}", ctx.text(name)),
            _ => continue,
        };
        let result = func.child_by_field_name("result").and_then(|result| {
            if result.kind() == "parameter_list" {
                result.named_child(0)?.child_by_field_name("type")
            } else {
                Some(result)
            }
        });
        let kind = result.map_or(BindingKind::Unknown, |ty| ctx.classify_type(ctx.text(ty)));
        ctx.results.entry(key).or_default().push(kind);
    }
}

pub(super) fn lower_computed_call(
    call: Node<'_>,
    func: Node<'_>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let (Some(operand), Some(field)) = (
        func.child_by_field_name("operand"),
        func.child_by_field_name("field").map(|f| ctx.text(f)),
    ) else {
        return;
    };
    extract_expr_effects(operand, ctx, out);
    if !ctx.has_driver_import() {
        return;
    }
    let line = call.start_position().row + 1;
    let callee = format!("<dynamic>.{field}");
    if types::is_acquire_method(field) {
        out.push(StmtIr::Unanalyzable { line, callee });
    } else if types::query_min_args(field).is_some_and(|min| arg_count(call) >= min)
        && may_be_pool(operand, ctx)
    {
        // No binding has this name, so the query is uncertain whenever a connection is held.
        let pool = callee.clone();
        out.push(StmtIr::PoolQuery { line, callee, pool });
    }
}

fn arg_count(call: Node<'_>) -> usize {
    call.child_by_field_name("arguments").map_or(0, |args| {
        let mut cursor = args.walk();
        args.named_children(&mut cursor)
            .filter(|arg| arg.kind() != "comment")
            .count()
    })
}

/// Whether a computed receiver could be a pool. Only a type this file settles rules it out.
fn may_be_pool(node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let is_type = |field, wanted| {
        node.child_by_field_name(field)
            .is_some_and(|ty| ctx.classify_type(ctx.text(ty)) == wanted)
    };
    match node.kind() {
        "parenthesized_expression" => node.named_child(0).is_none_or(|n| may_be_pool(n, ctx)),
        "unary_expression" => node
            .child_by_field_name("operand")
            .is_none_or(|n| may_be_pool(n, ctx)),
        "composite_literal" => is_type("type", BindingKind::Pool),
        "type_assertion_expression" => !is_type("type", BindingKind::NonPool),
        "call_expression" => call_may_return_pool(node, ctx),
        _ => true,
    }
}

fn call_may_return_pool(call: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let Some(func) = call.child_by_field_name("function") else {
        return true;
    };
    let key = if let Some(path) = selector_path(func, ctx).filter(|p| !p.contains('.')) {
        if ctx.concrete_structs.contains(&path) {
            return false;
        }
        path
    } else if let Some(field) = func.child_by_field_name("field").map(|f| ctx.text(f)) {
        // `conn.Conn()` is a checkout, which `extract_call_expr` already judges.
        if types::is_acquire_method(field)
            || selector_call(call, ctx).is_some_and(|(pkg, _)| ctx.is_sync_ctor(&pkg))
        {
            return false;
        }
        format!(".{field}")
    } else {
        return true;
    };
    ctx.results
        .get(&key)
        .is_none_or(|kinds| kinds.iter().any(|kind| *kind != BindingKind::NonPool))
}
