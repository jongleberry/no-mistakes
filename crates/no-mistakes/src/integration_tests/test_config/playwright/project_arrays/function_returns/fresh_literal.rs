use super::super::root_spreads::conditional::is_static_initializer;
use super::super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind, UnaryOperator};

pub(super) fn is_safe_console_log(
    expression: &Expression<'_>,
    local: &ExprMap<'_>,
    outer: &ExprMap<'_>,
    is_shadowed: &dyn Fn(&str) -> bool,
) -> bool {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    let Expression::Identifier(object) = unwrap_ts_wrappers(&member.object) else {
        return false;
    };
    object.name == "console"
        && !is_shadowed("console")
        && matches!(
            member.property.name.as_str(),
            "log" | "info" | "warn" | "debug" | "error"
        )
        && call.arguments.iter().all(|arg| {
            arg.as_expression()
                .is_some_and(|expr| is_static_initializer(expr, local, outer))
        })
}

pub(super) fn is_fresh_literal(
    expression: &Expression<'_>,
    is_shadowed: &dyn Fn(&str) -> bool,
) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            expr if is_primitive_literal(expr, is_shadowed) => {}
            Expression::UnaryExpression(unary)
                if matches!(
                    unary.operator,
                    UnaryOperator::Void
                        | UnaryOperator::LogicalNot
                        | UnaryOperator::UnaryPlus
                        | UnaryOperator::UnaryNegation
                        | UnaryOperator::BitwiseNot
                ) =>
            {
                pending.push(&unary.argument);
            }
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    let Some(inner) = element.as_expression() else {
                        return false;
                    };
                    pending.push(inner);
                }
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let ObjectPropertyKind::ObjectProperty(prop) = property else {
                        return false;
                    };
                    if prop.key.is_computed() && crate::ast::property_key_name(&prop.key).is_none()
                    {
                        return false;
                    }
                    pending.push(&prop.value);
                }
            }
            _ => return false,
        }
    }
    true
}

fn is_primitive_literal(expression: &Expression<'_>, is_shadowed: &dyn Fn(&str) -> bool) -> bool {
    match expression {
        Expression::NullLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::RegExpLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::Identifier(id) => id.name == "undefined" && !is_shadowed("undefined"),
        _ => false,
    }
}
