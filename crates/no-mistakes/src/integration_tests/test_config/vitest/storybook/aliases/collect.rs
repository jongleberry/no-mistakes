use super::entries::collect_object;
use super::maps::collect_map_call;
use super::{read_request_source, with_program, with_program_ctx, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, CallExpression, Expression, Statement,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn collect_aliases(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(list) => collect_array(list, ctx, depth, env, visited, out),
        Expression::ObjectExpression(object) => collect_object(object, ctx, env, out),
        Expression::Identifier(id) => {
            if let Some(value) = ctx.bindings.get(id.name.as_str()) {
                collect_aliases(value, ctx, depth + 1, env, visited, out);
            }
        }
        Expression::CallExpression(call) => collect_call(call, ctx, depth, env, visited, out),
        _ => {}
    }
}

fn collect_array(
    list: &ArrayExpression<'_>,
    ctx: &Ctx<'_, '_>,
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
            collect_aliases(expr, ctx, depth + 1, env, visited, out);
        }
    }
}

fn collect_call(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if collect_map_call(call, ctx, depth, env, visited, out) {
        return;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    let Some((path, imported, source)) = imported_module(callee.name.as_str(), ctx, visited) else {
        return;
    };
    let _ = with_program(&path, &source, |program, source| {
        with_program_ctx(program, source, &path, ctx.resolver, |local| {
            let Some(body) = local.functions.get(imported.as_str()) else {
                return Ok(());
            };
            for ret in body.statements.iter().filter_map(|stmt| match stmt {
                Statement::ReturnStatement(ret) => ret.argument.as_ref(),
                _ => None,
            }) {
                collect_aliases(ret, local, depth + 1, &BTreeMap::new(), visited, out);
            }
            Ok(())
        })
    });
}

fn imported_module(
    local_name: &str,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
) -> Option<(PathBuf, String, std::sync::Arc<str>)> {
    let binding = ctx.imports.get(local_name)?;
    let path = ctx.resolver.resolve(&binding.source, ctx.path)?;
    visited
        .insert((path.clone(), binding.imported.clone()))
        .then_some(())?;
    let source = read_request_source(&path).ok()?;
    Some((path, binding.imported.clone(), source))
}
