use super::{Registration, Runner};
use oxc_ast::{
    ast::{Argument, BindingPattern, Expression},
    AstKind,
};
use oxc_semantic::Semantic;

pub(super) fn registered_callback<'a>(
    semantic: &Semantic<'a>,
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
            Runner::Node | Runner::Playwright => inline_callback(second).or_else(|| {
                known_options(semantic, runner, second)?;
                inline_callback(last)
            }),
            Runner::Vitest | Runner::Global => match inline_callback(second) {
                Some(callback) => callback_with_timeout(callback, last),
                None => inline_callback(last),
            },
            Runner::Jest => callback_with_timeout(inline_callback(second)?, last),
        },
        _ => None,
    }
}

// A function in the second slot makes both runners ignore the third argument.
fn known_options(semantic: &Semantic<'_>, runner: Runner, arg: &Argument<'_>) -> Option<()> {
    let value = arg.as_expression()?.get_inner_expression();
    if runner == Runner::Node && (value.is_null() || value.is_void()) {
        return Some(());
    }
    let Expression::Identifier(id) = value else {
        return matches!(value, Expression::ObjectExpression(_)).then_some(());
    };
    let scope = semantic.scoping();
    let Some(symbol) = scope.get_reference(id.reference_id.get()?).symbol_id() else {
        return (runner == Runner::Node && value.is_undefined()).then_some(());
    };
    let AstKind::VariableDeclarator(decl) = semantic.nodes().kind(scope.symbol_declaration(symbol))
    else {
        return None;
    };
    if !scope.symbol_flags(symbol).is_const_variable() {
        return None;
    }
    (matches!(decl.id, BindingPattern::BindingIdentifier(_))
        && matches!(
            decl.init.as_ref()?.get_inner_expression(),
            Expression::ObjectExpression(_)
        ))
    .then_some(())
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
