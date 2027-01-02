use super::entries::{collect_object, collect_rollup_entry};
use super::imports::with_imported_symbol;
use super::maps::collect_map_call;
use super::scope::{CallArgs, Resolved, Scope};
use super::MAX_DEPTH;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, CallExpression, Expression};
use std::collections::BTreeSet;
use std::path::PathBuf;

mod returns;

use returns::{call_literal_args, collect_body_returns, collect_fn_expr_returns};

pub(super) fn collect_aliases<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(list) => collect_array(list, scope, depth, visited, out),
        Expression::ObjectExpression(object) => collect_object(object, scope, out),
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if let Some(Resolved::Expr(value, value_scope)) = scope.lookup_ident(name) {
                collect_aliases(value, &value_scope, depth + 1, visited, out);
                return;
            }
            if scope.is_local(name) {
                return;
            }
            with_imported_symbol(
                name,
                scope.ctx,
                depth,
                visited,
                |imported, local, visited| {
                    if !local.reassigned.contains(imported) {
                        if let Some(value) = local.bindings.get(imported) {
                            let top = Scope::top(local);
                            collect_aliases(value, &top, depth + 1, visited, out);
                        }
                    }
                },
            );
        }
        Expression::CallExpression(call) => collect_call(call, scope, depth, visited, out),
        _ => {}
    }
}

fn collect_array<'a>(
    list: &'a ArrayExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    for element in &list.elements {
        let item = match element {
            ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
            _ => element.as_expression(),
        };
        if let Some(expr) = item {
            match unwrap_ts_wrappers(expr) {
                Expression::ObjectExpression(object) => {
                    collect_rollup_entry(object, scope, out);
                }
                other => collect_aliases(other, scope, depth + 1, visited, out),
            }
        }
    }
}

fn collect_call<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if collect_map_call(call, scope, depth, visited, out) {
        return;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    let name = callee.name.as_str();
    if let Some(Resolved::Expr(value, def_scope)) = scope.lookup_local(name) {
        collect_fn_expr_returns(
            value,
            &def_scope,
            CallArgs::SameFile(call, scope),
            depth + 1,
            visited,
            out,
        );
        return;
    }
    if scope.is_local(name) {
        return;
    }
    if let Some((body, params)) = scope.ctx.functions.body_and_params(name) {
        let inner = Scope::top(scope.ctx).child_from_call(
            body,
            params,
            None,
            CallArgs::SameFile(call, scope),
        );
        collect_body_returns(body, &inner, depth + 1, visited, out);
        return;
    }
    if let Some(value) = scope.resolve_top(name) {
        let top = Scope::top(scope.ctx);
        collect_fn_expr_returns(
            value,
            &top,
            CallArgs::SameFile(call, scope),
            depth + 1,
            visited,
            out,
        );
        return;
    }
    let literal_args = call_literal_args(call, scope);
    with_imported_symbol(
        name,
        scope.ctx,
        depth,
        visited,
        |imported, local, visited| {
            let top = Scope::top(local);
            let args = CallArgs::Literals(&literal_args);
            if let Some((body, params)) = local.functions.body_and_params(imported) {
                let inner = top.child_from_call(body, params, None, args);
                collect_body_returns(body, &inner, depth + 1, visited, out);
            } else if !local.reassigned.contains(imported) {
                if let Some(value) = local.bindings.get(imported) {
                    collect_fn_expr_returns(value, &top, args, depth + 1, visited, out);
                }
            }
        },
    );
}
