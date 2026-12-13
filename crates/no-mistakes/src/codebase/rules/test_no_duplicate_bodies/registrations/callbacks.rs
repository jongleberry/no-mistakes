use super::{Registration, Runner};
use oxc_ast::{
    ast::{Argument, BindingPattern, Expression, ObjectMethodKind, ObjectPropertyKind},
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
                match second_argument(semantic, runner, second)? {
                    Second::Options => inline_callback(last),
                    Second::Unknown if *kind == Registration::Suite => inline_callback(last),
                    Second::Unknown | Second::Callback => None,
                }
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

enum Second {
    Options,
    Callback,
    Unknown,
}

// An ambiguous test body could be ignored by the runner. For suites, keep
// analyzing nested registrations unless the second argument is a callback.
fn second_argument(semantic: &Semantic<'_>, runner: Runner, arg: &Argument<'_>) -> Option<Second> {
    let value = arg.as_expression()?.get_inner_expression();
    if runner == Runner::Node && (value.is_null() || value.is_void()) {
        return Some(Second::Options);
    }
    let Expression::Identifier(id) = value else {
        return Some(member_callback(semantic, value).unwrap_or_else(|| classify(value)));
    };
    let scope = semantic.scoping();
    let Some(symbol) = scope.get_reference(id.reference_id.get()?).symbol_id() else {
        return Some(if runner == Runner::Node && value.is_undefined() {
            Second::Options
        } else {
            Second::Unknown
        });
    };
    Some(
        match semantic.nodes().kind(scope.symbol_declaration(symbol)) {
            AstKind::Function(_) => Second::Callback,
            AstKind::VariableDeclarator(decl)
                if scope.symbol_flags(symbol).is_const_variable()
                    && matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
            {
                decl.init.as_ref().map_or(Second::Unknown, |init| {
                    classify(init.get_inner_expression())
                })
            }
            _ => Second::Unknown,
        },
    )
}

// Resolve only a static member of a direct object binding. Walk backwards
// because a later key or spread can replace an earlier method.
fn member_callback(semantic: &Semantic<'_>, value: &Expression<'_>) -> Option<Second> {
    let member = value.get_member_expr()?;
    let name = member.static_property_name()?.as_str()?;
    let id = member
        .object()
        .get_inner_expression()
        .get_identifier_reference()?;
    let scope = semantic.scoping();
    let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
    let decl = semantic
        .nodes()
        .kind(scope.symbol_declaration(symbol))
        .as_variable_declarator()?;
    scope
        .symbol_flags(symbol)
        .is_const_variable()
        .then_some(())?;
    decl.id.get_binding_identifier()?;
    if let Expression::ObjectExpression(object) = decl.init.as_ref()?.get_inner_expression() {
        for property in object.properties.iter().rev() {
            if property.key()?.static_name()? == name {
                return match property {
                    ObjectPropertyKind::MethodProperty(method)
                        if method.kind == ObjectMethodKind::Method =>
                    {
                        Some(Second::Callback)
                    }
                    ObjectPropertyKind::ObjectProperty(prop) => {
                        Some(classify(prop.value.get_inner_expression()))
                    }
                    _ => None,
                };
            }
        }
    }
    None
}

fn classify(value: &Expression<'_>) -> Second {
    match value {
        Expression::ObjectExpression(_) => Second::Options,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Second::Callback
        }
        _ => Second::Unknown,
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
