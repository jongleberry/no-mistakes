use super::names::{Names, PrimitiveKind, ValueKind};
use oxc_ast::ast::*;

const ARRAY: ValueKind = ValueKind::Array {
    element: None,
    empty: false,
    length: None,
};

pub(super) fn matching_kind(
    names: &Names,
    expression: &Expression<'_>,
    annotation: &TSType<'_>,
) -> Option<ValueKind> {
    let annotation = inner_type(annotation);
    let annotated = names.type_kind(annotation)?;
    let runtime = kind(names, expression, 0)?;
    match annotated {
        ValueKind::Array { .. } if runtime == ARRAY => Some(annotated),
        ValueKind::Builtin if runtime == ValueKind::Builtin => {
            matches_constructor(expression, annotation).then_some(annotated)
        }
        _ => (annotated == runtime).then_some(annotated),
    }
}

fn inner_type<'n, 'a>(mut annotation: &'n TSType<'a>) -> &'n TSType<'a> {
    while let TSType::TSParenthesizedType(group) = annotation {
        annotation = &group.type_annotation;
    }
    annotation
}

fn matches_constructor(expression: &Expression<'_>, annotation: &TSType<'_>) -> bool {
    let TSType::TSTypeReference(reference) = annotation else {
        return false;
    };
    let TSTypeName::IdentifierReference(name) = &reference.type_name else {
        return false;
    };
    let expected = match name.name.as_str() {
        "ReadonlyMap" => "Map",
        "ReadonlySet" => "Set",
        name => name,
    };
    match expression.get_inner_expression() {
        Expression::NewExpression(new) => {
            matches!(&new.callee, Expression::Identifier(id) if id.name == expected)
        }
        Expression::RegExpLiteral(_) => expected == "RegExp",
        _ => false,
    }
}

fn kind(names: &Names, expression: &Expression<'_>, depth: u8) -> Option<ValueKind> {
    if depth >= 8 {
        return None;
    }
    let next = |expression| kind(names, expression, depth + 1);
    match expression.get_inner_expression() {
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => Some(ValueKind::String),
        Expression::NumericLiteral(_) => Some(ValueKind::Number),
        Expression::BooleanLiteral(_) => Some(ValueKind::Boolean),
        Expression::BigIntLiteral(_) => Some(ValueKind::BigInt),
        Expression::RegExpLiteral(_) => Some(ValueKind::Builtin),
        Expression::ArrayExpression(_) => Some(ARRAY),
        Expression::NewExpression(new) => constructor(names, &new.callee),
        Expression::CallExpression(call) => call_kind(names, call, depth + 1),
        Expression::ConditionalExpression(cond) => {
            let left = next(&cond.consequent)?;
            (next(&cond.alternate) == Some(left)).then_some(left)
        }
        Expression::LogicalExpression(logical) => {
            let left = next(&logical.left)?;
            (next(&logical.right) == Some(left)).then_some(left)
        }
        Expression::UnaryExpression(unary) => unary_kind(unary.operator, next(&unary.argument)),
        Expression::BinaryExpression(binary) if binary.operator.is_arithmetic() => {
            binary_kind(binary.operator, next(&binary.left), next(&binary.right))
        }
        _ => None,
    }
}

fn constructor(names: &Names, callee: &Expression<'_>) -> Option<ValueKind> {
    let Expression::Identifier(id) = callee.get_inner_expression() else {
        return None;
    };
    if !names.global(id.name.as_str()) {
        return None;
    }
    match id.name.as_str() {
        "Array" => Some(ARRAY),
        "Promise" => Some(ValueKind::Promise),
        "Map" | "Set" | "RegExp" => Some(ValueKind::Builtin),
        _ => None,
    }
}

fn call_kind(names: &Names, call: &CallExpression<'_>, depth: u8) -> Option<ValueKind> {
    let Expression::StaticMemberExpression(method) = call.callee.get_inner_expression() else {
        return None;
    };
    let receiver = method.object.get_inner_expression();
    let method = method.property.name.as_str();
    let standard_argument = || {
        call.arguments.first().is_none_or(|argument| {
            argument.as_expression().is_some_and(|value| {
                kind(names, value, depth)
                    .and_then(PrimitiveKind::from_value)
                    .is_some()
            })
        })
    };
    if let Expression::Identifier(id) = receiver {
        if !names.global(id.name.as_str()) {
            return None;
        }
        return match (id.name.as_str(), method) {
            ("Array", "from" | "of") => Some(ARRAY),
            ("Promise", "resolve") if standard_argument() => Some(ValueKind::Promise),
            _ => None,
        };
    }
    if kind(names, receiver, depth) != Some(ValueKind::String) {
        return None;
    }
    let literal_pattern = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .is_some_and(|value| matches!(value.get_inner_expression(), Expression::RegExpLiteral(_)));
    if call.arguments.is_empty() || (!literal_pattern && !standard_argument()) {
        return None;
    }
    match method {
        "split" => Some(ARRAY),
        "replace" | "replaceAll" => Some(ValueKind::String),
        _ => None,
    }
}

fn unary_kind(operator: UnaryOperator, argument: Option<ValueKind>) -> Option<ValueKind> {
    match operator {
        UnaryOperator::UnaryPlus => Some(ValueKind::Number),
        UnaryOperator::LogicalNot | UnaryOperator::Delete => Some(ValueKind::Boolean),
        UnaryOperator::Typeof => Some(ValueKind::String),
        UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => {
            argument.filter(|kind| matches!(kind, ValueKind::Number | ValueKind::BigInt))
        }
        UnaryOperator::Void => None,
    }
}

fn binary_kind(
    operator: BinaryOperator,
    left: Option<ValueKind>,
    right: Option<ValueKind>,
) -> Option<ValueKind> {
    if operator == BinaryOperator::Addition && [left, right].contains(&Some(ValueKind::String)) {
        return Some(ValueKind::String);
    }
    left.filter(|kind| matches!(kind, ValueKind::Number | ValueKind::BigInt) && left == right)
}
