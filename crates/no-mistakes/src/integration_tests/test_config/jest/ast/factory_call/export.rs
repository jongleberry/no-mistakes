use super::super::spreads::Scope;
use super::super::{factory, shared};
use super::reexport::{
    cjs_exported_object, cjs_named_export_expr, lookup_default_reexport, lookup_named_reexport,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, Declaration, Expression, Function, ObjectPropertyKind, Program,
    Statement,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

mod named;

#[derive(Clone, Copy)]
pub(super) enum Callee<'a> {
    Arrow(&'a ArrowFunctionExpression<'a>),
    Function(&'a Function<'a>),
}

impl<'a> Callee<'a> {
    pub(super) fn span_start(self) -> u32 {
        match self {
            Callee::Arrow(arrow) => arrow.span.start,
            Callee::Function(func) => func.span.start,
        }
    }
}

pub(super) enum ExportLookup<'a> {
    Local(Callee<'a>),
    Reexport(PathBuf, String),
    StarReexport(Vec<PathBuf>),
    NotFound,
}

pub(super) fn top_level_functions<'a>(
    program: &'a Program<'a>,
) -> BTreeMap<String, &'a Function<'a>> {
    let mut fns = BTreeMap::new();
    for statement in &program.body {
        let func = match statement {
            Statement::FunctionDeclaration(func) => Some(func.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(func) => Some(func.as_ref()),
                _ => None,
            },
            _ => None,
        };
        if let Some(func) = func {
            if let Some(id) = &func.id {
                fns.insert(id.name.to_string(), func);
            }
        }
    }
    fns
}

pub(super) fn resolve_callee_expr<'a>(
    expr: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    let value = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
    match value {
        Expression::ArrowFunctionExpression(arrow) => Some(Callee::Arrow(arrow)),
        Expression::FunctionExpression(func) => Some(Callee::Function(func)),
        Expression::Identifier(id) => fn_decls
            .get(id.name.as_str())
            .copied()
            .map(Callee::Function),
        _ => None,
    }
}

pub(super) fn lookup_export<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
    scope: &Scope<'_>,
) -> ExportLookup<'a> {
    if imported == "default" {
        if let Some(callee) = lookup_default_local(program, bindings, fn_decls) {
            return ExportLookup::Local(callee);
        }
        return lookup_default_reexport(program, bindings, scope);
    }
    if let Some(callee) = named::lookup_named_local(program, imported, bindings, fn_decls) {
        return ExportLookup::Local(callee);
    }
    lookup_named_reexport(program, imported, bindings, scope)
}

fn lookup_default_local<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    program
        .body
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                    Some(Callee::Function(func))
                }
                _ => export
                    .declaration
                    .as_expression()
                    .and_then(|expr| resolve_callee_expr(expr, bindings, fn_decls)),
            },
            _ => None,
        })
        .or_else(|| {
            let expr = factory::exported_expression(program)?;
            resolve_callee_expr(expr, bindings, fn_decls)
        })
}
