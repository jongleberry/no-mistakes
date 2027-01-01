use super::entries::{collect_object, collect_rollup_entry};
use super::imports::with_imported_symbol;
use super::maps::collect_map_call;
use super::scope::Scope;
use super::MAX_DEPTH;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ArrowFunctionBody, CallExpression, Expression,
    FunctionBody, Statement,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn collect_aliases<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(list) => collect_array(list, scope, depth, env, visited, out),
        Expression::ObjectExpression(object) => collect_object(object, scope, env, out),
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if let Some(value) = scope.resolve_ident(name) {
                collect_aliases(value, scope, depth + 1, env, visited, out);
                return;
            }
            with_imported_symbol(
                name,
                scope.ctx,
                depth,
                visited,
                |imported, local, visited| {
                    if let Some(value) = local.bindings.get(imported) {
                        collect_aliases(
                            value,
                            &Scope::top(local),
                            depth + 1,
                            &BTreeMap::new(),
                            visited,
                            out,
                        );
                    }
                },
            );
        }
        Expression::CallExpression(call) => collect_call(call, scope, depth, env, visited, out),
        _ => {}
    }
}

fn collect_array<'a>(
    list: &'a ArrayExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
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
                    collect_rollup_entry(object, scope, env, out);
                }
                other => collect_aliases(other, scope, depth + 1, env, visited, out),
            }
        }
    }
}

fn collect_call<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if collect_map_call(call, scope, depth, env, visited, out) {
        return;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    let name = callee.name.as_str();
    if let Some(body) = scope.ctx.functions.get(name) {
        collect_fn_body_returns(body, scope.ctx, depth + 1, env, visited, out);
        return;
    }
    if let Some(value) = scope.resolve_ident(name) {
        collect_fn_expr_returns(value, scope, depth + 1, env, visited, out);
        return;
    }
    with_imported_symbol(
        name,
        scope.ctx,
        depth,
        visited,
        |imported, local, visited| {
            if let Some(body) = local.functions.get(imported) {
                collect_fn_body_returns(body, local, depth + 1, &BTreeMap::new(), visited, out);
            } else if let Some(value) = local.bindings.get(imported) {
                collect_fn_expr_returns(
                    value,
                    &Scope::top(local),
                    depth + 1,
                    &BTreeMap::new(),
                    visited,
                    out,
                );
            }
        },
    );
}

fn collect_fn_body_returns<'a>(
    body: &'a FunctionBody<'a>,
    ctx: &Ctx<'a, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let inner = Scope::from_body(ctx, body, None);
    for stmt in &body.statements {
        if let Statement::ReturnStatement(ret) = stmt {
            if let Some(arg) = &ret.argument {
                collect_aliases(arg, &inner, depth, env, visited, out);
            }
        }
    }
}

fn collect_fn_expr_returns<'a>(
    value: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                collect_fn_body_returns(body, scope.ctx, depth, env, visited, out);
            }
            body => {
                if let Some(expr) = body.as_expression() {
                    collect_aliases(expr, scope, depth, env, visited, out);
                }
            }
        },
        Expression::FunctionExpression(func) => {
            if let Some(body) = func.body.as_deref() {
                collect_fn_body_returns(body, scope.ctx, depth, env, visited, out);
            }
        }
        _ => {}
    }
}
