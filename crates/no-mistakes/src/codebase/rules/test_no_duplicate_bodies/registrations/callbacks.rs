use super::{Registration, Runner};
use oxc_ast::ast::{Argument, Expression};

pub(super) fn registered_callback<'a>(
    runner: Runner,
    kind: &Registration,
    args: &'a [Argument<'a>],
) -> Option<&'a Expression<'a>> {
    match args {
        [callback]
            if runner == Runner::Node
                || (runner == Runner::Playwright && *kind == Registration::Suite) =>
        {
            inline_callback(callback)
        }
        [_, callback] => inline_callback(callback),
        [_, second, last] => match runner {
            Runner::Node | Runner::Playwright => {
                inline_callback(second).or_else(|| inline_callback(last))
            }
            Runner::Vitest | Runner::Global => match inline_callback(second) {
                Some(callback) => callback_with_timeout(callback, last),
                None => inline_callback(last),
            },
            Runner::Jest => callback_with_timeout(inline_callback(second)?, last),
        },
        _ => None,
    }
}

fn callback_with_timeout<'a>(
    callback: &'a Expression<'a>,
    timeout: &'a Argument<'a>,
) -> Option<&'a Expression<'a>> {
    if matches!(
        timeout.as_expression()?.get_inner_expression(),
        Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
    ) {
        return None;
    }
    Some(callback)
}

pub(super) fn inline_callback<'a>(arg: &'a Argument<'a>) -> Option<&'a Expression<'a>> {
    let value = arg.as_expression()?.get_inner_expression();
    matches!(
        value,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
    .then_some(value)
}
