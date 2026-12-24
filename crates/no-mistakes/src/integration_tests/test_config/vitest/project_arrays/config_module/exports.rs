//! Finds the expression or function behind one export name.
//!
//! `shared_project_arrays::export_scan` turns an export straight into project
//! options and builds its own scope for that. Here the caller needs the syntax
//! itself, because the same export is read as a config, as a callback or as the
//! callee of `viteConfig(env)`, with the names the module changes left out.
use super::super::imports::ImportBinding;
use super::super::root_spreads;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BindingPattern, Declaration,
    ExportDefaultDeclarationKind, Expression, Function, Program, Statement,
};
use oxc_span::Span;

/// The runtime value behind one export name.
pub(super) enum Export<'a> {
    Value(&'a Expression<'a>),
    /// `module.exports = value`, which proves no declared deadline.
    CommonJs(&'a Expression<'a>),
    Function(&'a Function<'a>),
    /// `export { local as name }`
    Local(String, Span),
    /// `export { name } from './other'`
    From(ImportBinding, Span),
}

pub(super) fn find<'a>(program: &'a Program<'a>, name: &str) -> Option<Export<'a>> {
    program
        .body
        .iter()
        .find_map(|statement| in_statement(statement, name))
}

pub(super) fn star_sources(program: &Program<'_>) -> Vec<String> {
    root_spreads::star_barrel_sources(program)
        .map(|source| source.into_owned())
        .collect()
}

fn in_statement<'a>(statement: &'a Statement<'a>, name: &str) -> Option<Export<'a>> {
    let named = |exported: &oxc_ast::ast::ModuleExportName<'_>| {
        crate::ast::module_export_name(exported) == name
    };
    match statement {
        Statement::ExportDefaultDeclaration(export) if name == "default" => {
            match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => function
                    .body
                    .is_some()
                    .then_some(Export::Function(function)),
                value => value.as_expression().map(Export::Value),
            }
        }
        Statement::TSExportAssignment(export) if name == "default" => {
            Some(Export::CommonJs(&export.expression))
        }
        Statement::ExpressionStatement(statement) if name == "default" => {
            module_exports(&statement.expression).map(Export::CommonJs)
        }
        Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
            let specifier = export
                .specifiers
                .iter()
                .find(|item| !item.export_kind.is_type() && named(&item.exported))?;
            let local = crate::ast::module_export_name(&specifier.local).into_owned();
            Some(Export::Local(local, specifier.span))
        }
        Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
            let specifier = export
                .specifiers
                .iter()
                .find(|item| !item.export_kind.is_type() && named(&item.exported))?;
            let import = ImportBinding {
                source: crate::ast::js_literal(&export.source).into_owned(),
                imported: crate::ast::module_export_name(&specifier.local).into_owned(),
            };
            Some(Export::From(import, specifier.span))
        }
        Statement::ExportDeclaration(export) => {
            match &export.declaration {
                Declaration::VariableDeclaration(variables) => variables
                    .declarations
                    .iter()
                    .find_map(|item| match &item.id {
                        BindingPattern::BindingIdentifier(id) if id.name == name => {
                            Some(Export::Local(name.to_owned(), id.span))
                        }
                        _ => None,
                    }),
                Declaration::FunctionDeclaration(function) => (function.body.is_some()
                    && function.id.as_ref().is_some_and(|id| id.name == name))
                .then_some(Export::Function(function)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn module_exports<'a>(expression: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::AssignmentExpression(assignment) = expression else {
        return None;
    };
    let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
        return None;
    };
    (assignment.operator == AssignmentOperator::Assign
        && member.property.name == "exports"
        && member.object.is_specific_id("module"))
    .then_some(&assignment.right)
}

/// The top-level function that a config names, such as `defineConfig(getConfig)`.
pub(super) fn declared_function<'a>(
    program: &'a Program<'a>,
    name: &str,
) -> Option<&'a Function<'a>> {
    program.body.iter().rev().find_map(|statement| {
        let function = match statement {
            Statement::FunctionDeclaration(function) => function,
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => function,
                _ => return None,
            },
            _ => return None,
        };
        (function.body.is_some() && function.id.as_ref().is_some_and(|id| id.name == name))
            .then_some(&**function)
    })
}
