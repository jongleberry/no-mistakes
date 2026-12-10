use super::{
    syntax::{static_key, Syntax},
    Value,
};
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use oxc_ast::ast::*;

pub(super) fn smoke_suite<'call, 'ast>(
    syntax: &Syntax<'_, '_>,
    call: &'call CallExpression<'ast>,
) -> Option<(ImportRef, &'call Expression<'ast>)> {
    if call.optional || !call_is_smoke(call) {
        return None;
    }
    let callback = call.arguments.last()?.as_expression()?;
    if !matches!(
        callback,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    ) {
        return None;
    }
    let mut callee = syntax.value(&call.callee)?;
    while let Value::Member(owner, method) = callee {
        match method.as_str() {
            "describe" => {
                let Value::Import(registrar) = *owner else {
                    return None;
                };
                return Some((registrar, callback));
            }
            "only" | "serial" | "parallel" | "skip" => callee = *owner,
            _ => return None,
        }
    }
    None
}

pub(super) fn call_is_smoke(call: &CallExpression<'_>) -> bool {
    smoke_title(call) || call.arguments.iter().any(smoke_details)
}

fn smoke_details(arg: &Argument<'_>) -> bool {
    let Argument::ObjectExpression(details) = arg else {
        return false;
    };
    details.properties.iter().any(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        if !static_key(&property.key, "tag") {
            return false;
        }
        match &property.value {
            Expression::StringLiteral(tag) => tag.value == "@smoke",
            Expression::ArrayExpression(tags) => tags.elements.iter().any(|tag| {
                matches!(tag, ArrayExpressionElement::StringLiteral(tag) if tag.value == "@smoke")
            }),
            _ => false,
        }
    })
}

fn smoke_title(call: &CallExpression<'_>) -> bool {
    matches!(call.arguments.first(), Some(Argument::StringLiteral(title))
        if title.value.as_str().is_some_and(|title| title.split_whitespace().any(|word| word == "@smoke")))
}
