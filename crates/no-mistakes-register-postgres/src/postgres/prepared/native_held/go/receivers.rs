//! Go calls whose receiver is computed, such as `getPool().Exec(ctx, sql)`.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::extract_expr_effects;
use super::paths::selector_call;
use super::{types, GoCtx};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// Begin can also be a transaction savepoint. Resolve local overrides by receiver
/// in the declaring file, where the result's import aliases are known.
pub(super) fn collect_results(
    root: Node<'_>,
    ctx: &mut GoCtx<'_>,
    begin: &mut BTreeMap<String, BindingKind>,
) {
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
        if key == ".Begin" {
            if let Some(ty) = func
                .child_by_field_name("receiver")
                .and_then(|params| params.named_child(0))
                .and_then(|param| param.child_by_field_name("type"))
            {
                let receiver = base_type(ctx.text(ty));
                begin
                    .entry(receiver.to_owned())
                    .and_modify(|other| {
                        if *other != kind {
                            *other = BindingKind::Unknown;
                        }
                    })
                    .or_insert(kind);
            }
        } else {
            ctx.results.entry(key).or_default().push(kind);
        }
    }
}

pub(super) fn base_type(ty: &str) -> &str {
    types::without_type_args(ty.trim().trim_start_matches('*').trim())
}

/// Lowers side effects of a computed receiver (`start()` in `start().Run()`).
pub(super) fn lower_computed_receiver(
    call: Node<'_>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) -> bool {
    if let Some(func) = call
        .child_by_field_name("function")
        .filter(|f| f.kind() == "selector_expression")
        .filter(|_| selector_call(call, ctx).is_none())
    {
        if let Some(operand) = func.child_by_field_name("operand") {
            extract_expr_effects(operand, ctx, out);
        }
        return true;
    }
    false
}

/// Lowers side effects of evaluating the callee or computed receiver of `call`.
/// In Go, `go` evaluates the callee expression and receiver before starting the goroutine.
pub(super) fn lower_callee_effects(call: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if lower_computed_receiver(call, ctx, out) {
        return;
    }
    if let Some(func) = call.child_by_field_name("function").filter(|f| {
        !matches!(
            f.kind(),
            "identifier" | "func_literal" | "selector_expression"
        )
    }) {
        extract_expr_effects(func, ctx, out);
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
    if !ctx.has_driver_import() {
        return;
    }
    let line = call.start_position().row + 1;
    let callee = format!("<dynamic>.{field}");
    if types::is_acquire_method(field) {
        out.push(StmtIr::Unanalyzable { line, callee });
    } else if types::is_query_method(field) && is_declared_pool(operand, ctx) {
        // The type is a pool, but which one is unknown.
        let pool = callee.clone();
        out.push(StmtIr::OpaquePool {
            binding: pool.clone(),
        });
        out.push(StmtIr::PoolQuery { line, callee, pool });
    }
}

/// Whether this file declares a computed receiver as a pool. A type the file does not show, such
/// as the result of `tx.StmtContext(ctx, stmt)`, is no evidence of one.
fn is_declared_pool(node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    match node.kind() {
        "parenthesized_expression" => node
            .named_child(0)
            .is_some_and(|inner| is_declared_pool(inner, ctx)),
        "type_assertion_expression" => node
            .child_by_field_name("type")
            .is_some_and(|ty| ctx.classify_type(ctx.text(ty)) == BindingKind::Pool),
        "call_expression" => node
            .child_by_field_name("function")
            .is_some_and(|func| returns_pool(func, ctx)),
        _ => false,
    }
}

fn returns_pool(func: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let key = if func.kind() == "identifier" {
        ctx.text(func).to_owned()
    } else {
        let (Some(operand), Some(field)) = (
            func.child_by_field_name("operand"),
            func.child_by_field_name("field").map(|f| ctx.text(f)),
        ) else {
            return false;
        };
        // `conn.Conn()` is a checkout, which `lower_call` already judges, and a function of an
        // imported package is not the method this file declares.
        if types::is_acquire_method(field) || ctx.imports.contains_key(ctx.text(operand)) {
            return false;
        }
        format!(".{field}")
    };
    ctx.results
        .get(&key)
        .is_some_and(|kinds| kinds.contains(&BindingKind::Pool))
}
