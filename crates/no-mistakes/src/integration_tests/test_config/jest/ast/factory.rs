mod changes;
pub(super) mod lists;
use super::{shared, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentTarget, Expression, FunctionBody, ObjectExpression, Program,
    Statement,
};
use std::collections::BTreeMap;

pub(super) fn returned_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    let exported = exported_expression(program)?;
    let returned = returned_expression(shared::expression_value(exported, bindings))?;
    // The value of a call need not match any of its arguments.
    match unwrap_ts_wrappers(shared::expression_value(returned, bindings)) {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

/// The value of the last default export or `module.exports` assignment.
pub(super) fn exported_expression<'a>(program: &'a Program<'a>) -> Option<&'a Expression<'a>> {
    program
        .body
        .iter()
        .rev()
        .find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
            Statement::ExpressionStatement(statement) => {
                let Expression::AssignmentExpression(assignment) = &statement.expression else {
                    return None;
                };
                let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
                    return None;
                };
                (member.object.is_specific_id("module") && member.property.name == "exports")
                    .then_some(&assignment.right)
            }
            _ => None,
        })
}

/// The direct return of a parameterless function with no branching statements.
pub(super) fn returned_expression<'a>(value: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(arrow) if arrow.params.items.is_empty() => {
            match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => single_return(body),
                body => body.as_expression(),
            }
        }
        Expression::FunctionExpression(function) if function.params.items.is_empty() => {
            single_return(function.body.as_ref()?)
        }
        _ => None,
    }
}

fn single_return<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    // A straight-line callback can still expose literal fields. Matcher and setup
    // lists built from local arrays are recovered later by `lists::apply`.
    let (last, prefix) = body.statements.split_last()?;
    if !prefix.iter().all(|item| {
        matches!(
            item,
            Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
        )
    }) {
        return None;
    }
    let Statement::ReturnStatement(statement) = last else {
        return None;
    };
    statement.argument.as_ref()
}
