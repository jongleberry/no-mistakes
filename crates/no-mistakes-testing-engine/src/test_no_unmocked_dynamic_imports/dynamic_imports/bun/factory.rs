//! A registration does not execute the returned exports. Only claim a
//! replacement for an export actually defined by a closed literal factory.
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Clone)]
pub struct Factory {
    pub name: Option<String>,
    pub body: Option<Range<u32>>,
    pub exports: Option<Vec<String>>,
}

pub(super) fn inspect(call: &CallExpression<'_>, name: Option<String>) -> Factory {
    let factory = call
        .arguments
        .get(1)
        .and_then(|arg| arg.as_expression())
        .map(Expression::get_inner_expression);
    let body = factory.and_then(|expr| {
        matches!(
            expr,
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        )
        .then(|| expr.span().start..expr.span().end)
    });
    Factory {
        name,
        body,
        exports: factory.and_then(exports),
    }
}

fn exports(factory: &Expression<'_>) -> Option<Vec<String>> {
    let Expression::ArrowFunctionExpression(arrow) = factory else {
        return None;
    };
    if arrow.r#async || !arrow.params.items.is_empty() || arrow.params.rest.is_some() {
        return None;
    }
    let Expression::ObjectExpression(object) = arrow.body.as_expression()?.get_inner_expression()
    else {
        return None;
    };
    object
        .properties
        .iter()
        .map(|entry| {
            let ObjectPropertyKind::ObjectProperty(property) = entry else {
                return None;
            };
            if property.key.is_computed()
                || !matches!(
                    property.value.get_inner_expression(),
                    Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                )
            {
                return None;
            }
            no_mistakes_ts_facts::ast::property_key_name(&property.key).map(|s| s.to_string())
        })
        .collect()
}
