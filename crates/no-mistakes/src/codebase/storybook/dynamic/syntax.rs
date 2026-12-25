//! The expression shapes around an `import()`.

use crate::codebase::storybook::local_name;
use oxc_ast::ast::{
    ArrowFunctionExpression, Expression, ImportDeclarationSpecifier, ImportExpression, Program,
    Statement,
};
use std::collections::HashSet;

pub(super) fn import_expression<'e, 'a>(
    expression: &'e Expression<'a>,
) -> Option<&'e ImportExpression<'a>> {
    match expression.get_inner_expression() {
        Expression::ImportExpression(import) => Some(import),
        _ => None,
    }
}

pub(super) fn awaited_import<'e, 'a>(
    expression: &'e Expression<'a>,
) -> Option<&'e ImportExpression<'a>> {
    match expression.get_inner_expression() {
        Expression::AwaitExpression(awaited) => import_expression(&awaited.argument),
        _ => None,
    }
}

/// The `import()` that a callback returns, awaited or not: an expression body,
/// or a block that only returns.
pub(super) fn returned_import<'e, 'a>(
    callback: &'e ArrowFunctionExpression<'a>,
) -> Option<&'e ImportExpression<'a>> {
    let returned = callback.body.as_expression().or_else(|| {
        match callback.body.as_function_body()?.statements.as_slice() {
            [Statement::ReturnStatement(statement)] => statement.argument.as_ref(),
            _ => None,
        }
    })?;
    awaited_import(returned).or_else(|| import_expression(returned))
}

pub(super) fn then_import<'e, 'a>(callee: &'e Expression<'a>) -> Option<&'e ImportExpression<'a>> {
    match callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) if member.property.name == "then" => {
            import_expression(&member.object)
        }
        _ => None,
    }
}

/// `lazy` or `React.lazy`, as the file writes it.
pub(in crate::codebase::storybook) fn callee_text(callee: &Expression<'_>) -> Option<String> {
    match callee.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.to_string()),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) => {
                Some(format!("{}.{}", object.name, member.property.name))
            }
            _ => None,
        },
        _ => None,
    }
}

/// How this file can write a function of React, such as `lazy`: its name, an
/// alias, or `React.lazy`.
pub(in crate::codebase::storybook) fn react_callees(
    program: &Program<'_>,
    function: &str,
) -> HashSet<String> {
    let imports = program.body.iter().filter_map(|statement| match statement {
        Statement::ImportDeclaration(import) if import.source.value == "react" => {
            import.specifiers.as_ref()
        }
        _ => None,
    });
    imports
        .flatten()
        .filter_map(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                (crate::ast::module_export_name(&named.imported) == function)
                    .then(|| named.local.name.to_string())
            }
            module => Some(format!("{}.{function}", local_name(module))),
        })
        .collect()
}
