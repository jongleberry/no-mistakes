use super::entries::collect_object;
use super::maps::collect_map_call;
use super::{read_request_source, with_program, with_program_ctx, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind, Statement};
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
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::ArrayExpression(list) => {
            for element in &list.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        collect_aliases(&spread.argument, ctx, depth + 1, env, visited, out);
                    }
                    _ => {
                        if let Some(item) = element.as_expression() {
                            collect_aliases(item, ctx, depth + 1, env, visited, out);
                        }
                    }
                }
            }
        }
        Expression::ObjectExpression(object) => {
            collect_object(object, ctx, env, out);
            for prop in object.properties.iter().rev() {
                if let ObjectPropertyKind::SpreadProperty(spread) = prop {
                    collect_aliases(&spread.argument, ctx, depth + 1, env, visited, out);
                }
            }
        }
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if !ctx.reassigned.contains(name) {
                if let Some(value) = ctx.bindings.get(name) {
                    collect_aliases(value, ctx, depth + 1, env, visited, out);
                    return;
                }
            }
            super::with_imported_module(name, ctx, visited, |imported, local, visited| {
                if let Some(value) = local.bindings.get(imported) {
                    collect_aliases(value, local, depth + 1, &BTreeMap::new(), visited, out);
                }
            });
        }
        Expression::CallExpression(call) => {
            if collect_map_call(call, ctx, depth, env, visited, out) {
                return;
            }
            let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
                return;
            };
            let name = callee.name.as_str();
            if let Some(body) = ctx.functions.get(name) {
                let mut returns = Vec::new();
                collect_returns(&body.statements, &mut returns);
                for ret in returns {
                    collect_aliases(ret, ctx, depth + 1, env, visited, out);
                }
                return;
            }
            super::with_imported_module(name, ctx, visited, |imported, local, visited| {
                if let Some(body) = local.functions.get(imported) {
                    let mut returns = Vec::new();
                    collect_returns(&body.statements, &mut returns);
                    for ret in returns {
                        collect_aliases(ret, local, depth + 1, &BTreeMap::new(), visited, out);
                    }
                } else if let Some(value) = local.bindings.get(imported) {
                    collect_aliases(value, local, depth + 1, &BTreeMap::new(), visited, out);
                }
            });
        }
        _ => {}
    }
}

pub(super) fn with_imported_module(
    local_name: &str,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    run: impl FnOnce(&str, &Ctx<'_, '_>, &mut BTreeSet<(PathBuf, String)>),
) {
    let Some(binding) = ctx.imports.get(local_name) else {
        return;
    };
    if !binding.source.starts_with('.') {
        return;
    }
    let Some(path) = ctx.resolver.resolve(&binding.source, ctx.path) else {
        return;
    };
    if !visited.insert((path.clone(), binding.imported.clone())) {
        return;
    }
    let Ok(source) = read_request_source(&path) else {
        return;
    };
    let _ = with_program(&path, &source, |program, source| {
        with_program_ctx(program, source, &path, ctx.resolver, |local| {
            run(&binding.imported, local, visited);
            Ok(())
        })
    });
}

pub(super) fn collect_returns<'a>(
    statements: &'a [Statement<'a>],
    out: &mut Vec<&'a Expression<'a>>,
) {
    for stmt in statements {
        match stmt {
            Statement::ReturnStatement(ret) => {
                if let Some(arg) = &ret.argument {
                    out.push(arg);
                }
            }
            Statement::BlockStatement(block) => collect_returns(&block.body, out),
            Statement::IfStatement(branch) => {
                if let Statement::BlockStatement(block) = &branch.consequent {
                    collect_returns(&block.body, out);
                }
                if let Some(Statement::BlockStatement(block)) = &branch.alternate {
                    collect_returns(&block.body, out);
                }
            }
            _ => {}
        }
    }
}
