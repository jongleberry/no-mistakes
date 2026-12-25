//! Collects top-level `async` helpers proven to leave caller builders alone.

use super::reassigned::ReassignedNames;
use crate::embedded::helpers::program::lower::{lower, Body, Ctx};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    Function, Program, Statement, VariableDeclaration, VariableDeclarationKind,
};

pub(super) fn collect(
    program: &Program<'_>,
    ctx: &Ctx<'_>,
    reassigned: &ReassignedNames<'_>,
    silent: &mut FxHashSet<String>,
) {
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(func) => check_function(func, ctx, reassigned, silent),
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(func) = &export.declaration
                {
                    check_function(func, ctx, reassigned, silent);
                }
            }
            Statement::VariableDeclaration(decl) => check_consts(decl, ctx, reassigned, silent),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(func) => {
                    check_function(func, ctx, reassigned, silent);
                }
                Declaration::VariableDeclaration(decl) => {
                    check_consts(decl, ctx, reassigned, silent);
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn check_function(
    func: &Function<'_>,
    ctx: &Ctx<'_>,
    reassigned: &ReassignedNames<'_>,
    silent: &mut FxHashSet<String>,
) {
    if !func.r#async || func.generator {
        return;
    }
    let (Some(id), Some(body)) = (&func.id, &func.body) else {
        return;
    };
    let name = id.name.as_str();
    if reassigned.contains(name) {
        return;
    }
    if lower(&func.params, Body::Statements(body), ctx).is_some_and(|p| p.keeps_builders()) {
        silent.insert(name.to_string());
    }
}

fn check_consts(
    decl: &VariableDeclaration<'_>,
    ctx: &Ctx<'_>,
    reassigned: &ReassignedNames<'_>,
    silent: &mut FxHashSet<String>,
) {
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &decl.declarations {
        let (BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declarator.id, &declarator.init)
        else {
            continue;
        };
        let name = id.name.as_str();
        if reassigned.contains(name) {
            continue;
        }
        let lowered = match unwrap_ts_wrappers(init) {
            Expression::ArrowFunctionExpression(arrow) if arrow.r#async => {
                let body = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => Body::Statements(body),
                    other => {
                        let Some(expr) = other.as_expression() else {
                            continue;
                        };
                        Body::Expression(expr)
                    }
                };
                lower(&arrow.params, body, ctx)
            }
            Expression::FunctionExpression(func) if func.r#async && !func.generator => func
                .body
                .as_ref()
                .and_then(|body| lower(&func.params, Body::Statements(body), ctx)),
            _ => None,
        };
        if lowered.is_some_and(|p| p.keeps_builders()) {
            silent.insert(name.to_string());
        }
    }
}
