use super::{syntax::Syntax, Value};
use crate::ast::property_key_name;
use crate::schema::ImportRef;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectExpression,
    ObjectPropertyKind,
};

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
    Some((suite_registrar(syntax, call)?, callback))
}

fn suite_registrar(syntax: &Syntax<'_, '_>, call: &CallExpression<'_>) -> Option<ImportRef> {
    if call.optional {
        return None;
    }
    let mut callee = syntax.value(&call.callee)?;
    while let Value::Member(owner, method) = callee {
        match method.as_str() {
            "describe" => {
                let Value::Import(registrar) = *owner else {
                    return None;
                };
                return Some(registrar);
            }
            "only" | "serial" | "parallel" | "skip" => callee = *owner,
            _ => return None,
        }
    }
    None
}

mod named;
pub(super) use named::named_suite;

pub(super) fn call_is_smoke(call: &CallExpression<'_>) -> bool {
    smoke_title(call) || call.arguments.iter().any(smoke_details)
}

fn smoke_details(arg: &Argument<'_>) -> bool {
    let Argument::ObjectExpression(details) = arg else {
        return false;
    };
    effective_smoke_tag(details).unwrap_or(false)
}

fn effective_smoke_tag(details: &ObjectExpression<'_>) -> Option<bool> {
    details
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match property_key_name(&property.key) {
                    Some(name) if name == "tag" => Some(is_smoke_tag(&property.value)),
                    None => Some(false),
                    _ => None,
                }
            }
            ObjectPropertyKind::MethodProperty(method) => match property_key_name(&method.key) {
                Some(name) if name != "tag" => None,
                _ => Some(false),
            },
            ObjectPropertyKind::SpreadProperty(spread) => {
                match spread.argument.get_inner_expression() {
                    Expression::ObjectExpression(object) => effective_smoke_tag(object),
                    // An unresolved spread can replace an earlier smoke tag.
                    _ => Some(false),
                }
            }
        })
}

fn is_smoke_tag(value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::StringLiteral(tag) => tag.value == "@smoke",
        Expression::ArrayExpression(tags) => tags.elements.iter().any(|tag| match tag {
            ArrayExpressionElement::StringLiteral(tag) => tag.value == "@smoke",
            ArrayExpressionElement::SpreadElement(spread) => is_smoke_tag(&spread.argument),
            _ => false,
        }),
        _ => false,
    }
}

fn smoke_title(call: &CallExpression<'_>) -> bool {
    let has_smoke = |title: &str| title.split_whitespace().any(|word| word == "@smoke");
    match call.arguments.first() {
        Some(Argument::StringLiteral(title)) => title.value.as_str().is_some_and(has_smoke),
        Some(Argument::TemplateLiteral(title)) if title.expressions.is_empty() => title
            .quasis
            .first()
            .is_some_and(|quasi| has_smoke(crate::ast::template_quasi_text(quasi).as_ref())),
        _ => false,
    }
}
