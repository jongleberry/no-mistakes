//! Reads static Vite `resolve.alias` entries configured by `.storybook/main`'s `viteFinal`.
use super::super::project_arrays::{config_root, with_program_ctx};
use super::shared;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, FunctionBody, ObjectExpression,
    ObjectPropertyKind, Program, Statement,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod collect;
mod config;
mod entries;
mod imports;
mod maps;
mod scope;

use config::{visit_config_statement, visit_returned_config};
use scope::Scope;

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
        let Some(hook) = find_vite_final(config, ctx) else {
            return Ok(());
        };
        match hook {
            ViteFinal::Body(body) => visit_vite_final_body(body, ctx, &mut visited, &mut out),
            ViteFinal::Arrow(arrow) => visit_vite_final_arrow(arrow, ctx, &mut visited, &mut out),
        }
        Ok(())
    });
    out
}

enum ViteFinal<'a> {
    Body(&'a FunctionBody<'a>),
    Arrow(&'a ArrowFunctionExpression<'a>),
}

fn find_vite_final<'a>(
    object: &'a ObjectExpression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<ViteFinal<'a>> {
    object
        .properties
        .iter()
        .find_map(|property| match property {
            ObjectPropertyKind::MethodProperty(method)
                if no_mistakes_ts_facts::ast::property_key_name(&method.key).as_deref()
                    == Some("viteFinal") =>
            {
                method.value.body.as_deref().map(ViteFinal::Body)
            }
            ObjectPropertyKind::ObjectProperty(prop)
                if no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                    == Some("viteFinal") =>
            {
                match unwrap_ts_wrappers(shared::expression_value(&prop.value, &ctx.bindings)) {
                    Expression::ArrowFunctionExpression(arrow) => Some(ViteFinal::Arrow(arrow)),
                    Expression::FunctionExpression(func) => {
                        func.body.as_deref().map(ViteFinal::Body)
                    }
                    Expression::Identifier(id) => ctx
                        .functions
                        .get(id.name.as_str())
                        .copied()
                        .map(ViteFinal::Body),
                    _ => None,
                }
            }
            _ => None,
        })
}

fn visit_vite_final_body<'a>(
    body: &'a FunctionBody<'a>,
    ctx: &Ctx<'a, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let scope = Scope::from_body(ctx, body);
    for stmt in &body.statements {
        match stmt {
            Statement::ReturnStatement(ret) => {
                if let Some(arg) = &ret.argument {
                    visit_returned_config(arg, &scope, 0, visited, out);
                }
            }
            Statement::ExpressionStatement(expr) => {
                visit_config_statement(&expr.expression, &scope, visited, out);
            }
            _ => {}
        }
    }
}

fn visit_vite_final_arrow<'a>(
    arrow: &'a ArrowFunctionExpression<'a>,
    ctx: &Ctx<'a, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => visit_vite_final_body(body, ctx, visited, out),
        body => {
            if let Some(expr) = body.as_expression() {
                visit_returned_config(expr, &Scope::top(ctx), 0, visited, out);
            }
        }
    }
}
