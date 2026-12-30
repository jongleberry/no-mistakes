pub(super) mod lists;
use super::{shared, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentTarget, Expression, FunctionBody, ObjectExpression, Program,
    Statement,
};
use std::collections::BTreeMap;

fn callback_body<'a>(value: &'a Expression<'a>) -> Option<&'a FunctionBody<'a>> {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(arrow) if !arrow.params.has_parameter() => {
            match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => Some(body),
                _ => None,
            }
        }
        Expression::FunctionExpression(function)
            if !function.params.has_parameter() && !function.generator =>
        {
            function.body.as_deref()
        }
        _ => None,
    }
}

pub(super) fn config<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> (
    Option<&'a ObjectExpression<'a>>,
    Option<&'a FunctionBody<'a>>,
) {
    if let Some(object) = shared::default_export_object(program, bindings) {
        return (Some(object), None);
    }
    let callback = exported_expression(program).map(|e| shared::expression_value(e, bindings));
    let body = callback.and_then(callback_body);
    if let Some(body) = body {
        bindings.extend(shared::function_body_bindings(body));
    }
    let object =
        callback.and_then(returned_expression).and_then(|returned| {
            match unwrap_ts_wrappers(shared::expression_value(returned, bindings)) {
                Expression::ObjectExpression(object) => Some(object.as_ref()),
                _ => None,
            }
        });
    (object, body)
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

pub(super) fn returned_expression<'a>(value: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    if let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(value) {
        if !arrow.params.has_parameter()
            && !matches!(arrow.body, ArrowFunctionBody::FunctionBody(_))
        {
            return arrow.body.as_expression();
        }
    }
    let Statement::ReturnStatement(statement) = callback_body(value)?.statements.last()? else {
        return None;
    };
    statement.argument.as_ref()
}
