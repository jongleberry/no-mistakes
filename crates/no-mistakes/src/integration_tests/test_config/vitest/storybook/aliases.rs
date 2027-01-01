//! Reads static Vite `resolve.alias` entries returned by `.storybook/main`'s `viteFinal`.
use super::super::project_arrays::{config_root, with_program_ctx};
use super::shared;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, FunctionBody, ObjectExpression,
    ObjectPropertyKind, Program,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod collect;
mod entries;
mod maps;
mod targets;

use collect::{collect_aliases, collect_returns, with_imported_module};

const MAX_DEPTH: usize = 6;

pub(super) fn extract(
    program: &Program<'_>,
    source: &str,
    main: &Path,
    resolver: &dyn ImportResolution,
) -> Vec<ModuleNameMapping> {
    let mut visited = BTreeSet::new();
    let mut out = Vec::new();
    let _ = with_program_ctx(program, source, main, resolver, |ctx| {
        let Some(config) = shared::default_export_object(program, &ctx.bindings) else {
            return Ok(());
        };
        let Some(hook) = find_vite_final(config) else {
            return Ok(());
        };
        match hook {
            ViteFinal::Body(body) => visit_vite_final_body(body, ctx, &mut visited, &mut out),
            ViteFinal::Arrow(arrow) => visit_vite_final_arrow(arrow, ctx, &mut visited, &mut out),
            ViteFinal::Expr(expr) => visit_vite_final_expr(expr, ctx, 0, &mut visited, &mut out),
        }
        Ok(())
    });
    out
}

enum ViteFinal<'a> {
    Body(&'a FunctionBody<'a>),
    Arrow(&'a ArrowFunctionExpression<'a>),
    Expr(&'a Expression<'a>),
}

fn find_vite_final<'a>(object: &'a ObjectExpression<'a>) -> Option<ViteFinal<'a>> {
    let mut found = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::MethodProperty(method) => {
                if no_mistakes_ts_facts::ast::property_key_name(&method.key).as_deref()
                    == Some("viteFinal")
                {
                    found = method.value.body.as_deref().map(ViteFinal::Body);
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                if no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                    != Some("viteFinal")
                {
                    continue;
                }
                found = match unwrap_ts_wrappers(&prop.value) {
                    Expression::FunctionExpression(func) => {
                        func.body.as_deref().map(ViteFinal::Body)
                    }
                    Expression::ArrowFunctionExpression(arrow) => Some(ViteFinal::Arrow(arrow)),
                    expr => Some(ViteFinal::Expr(expr)),
                };
            }
            ObjectPropertyKind::SpreadProperty(_) => {}
        }
    }
    found
}

fn visit_vite_final_body(
    body: &FunctionBody<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let mut returns = Vec::new();
    collect_returns(&body.statements, &mut returns);
    for expr in returns {
        visit_returned_config(expr, ctx, visited, out);
    }
}

fn visit_vite_final_arrow(
    arrow: &ArrowFunctionExpression<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => visit_vite_final_body(body, ctx, visited, out),
        body => {
            if let Some(expr) = body.as_expression() {
                visit_returned_config(expr, ctx, visited, out);
            }
        }
    }
}

fn visit_vite_final_expr(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return;
    };
    let name = id.name.as_str();
    if let Some(body) = ctx.functions.get(name) {
        visit_vite_final_body(body, ctx, visited, out);
        return;
    }
    if !ctx.reassigned.contains(name) {
        if let Some(value) = ctx.bindings.get(name) {
            visit_fn_value(value, ctx, visited, out);
            return;
        }
    }
    with_imported_module(name, ctx, visited, |imported, local, visited| {
        if let Some(body) = local.functions.get(imported) {
            visit_vite_final_body(body, local, visited, out);
        } else if let Some(value) = local.bindings.get(imported) {
            visit_fn_value(value, local, visited, out);
        }
    });
}

fn visit_fn_value(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match unwrap_ts_wrappers(value) {
        Expression::FunctionExpression(func) => {
            if let Some(body) = func.body.as_deref() {
                visit_vite_final_body(body, ctx, visited, out);
            }
        }
        Expression::ArrowFunctionExpression(arrow) => {
            visit_vite_final_arrow(arrow, ctx, visited, out);
        }
        _ => {}
    }
}

fn visit_returned_config(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Expression::ObjectExpression(config) =
        unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings))
    else {
        return;
    };
    let Some(resolve) = shared::property_expression_deep(config, "resolve", &ctx.bindings) else {
        return;
    };
    let Expression::ObjectExpression(resolve) =
        unwrap_ts_wrappers(shared::expression_value(resolve, &ctx.bindings))
    else {
        return;
    };
    let Some(alias) = shared::property_expression_deep(resolve, "alias", &ctx.bindings) else {
        return;
    };
    collect_aliases(alias, ctx, 0, &BTreeMap::new(), visited, out);
}
