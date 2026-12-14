use super::super::{root_spreads::conditional::is_static_initializer, ExprMap};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::Scope;
use oxc_ast::ast::{
    ArrayExpressionElement, ChainElement, Expression, ObjectPropertyKind, UnaryOperator,
};
use std::collections::BTreeSet;

pub(super) fn references_local_name(
    expression: &Expression<'_>,
    body_bindings: &ExprMap<'_>,
    local_fns: &BTreeSet<&str>,
) -> bool {
    let mut pending = vec![expression];
    let mut seen_bindings = BTreeSet::new();
    while let Some(raw) = pending.pop() {
        let value = unwrap_ts_wrappers(raw);
        if let Expression::Identifier(id) = value {
            let name = id.name.as_str();
            if local_fns.contains(name) {
                return true;
            }
            if let Some(init) = body_bindings.get(name) {
                if seen_bindings.insert(name) {
                    pending.push(init);
                }
            }
            continue;
        }
        push_referenced_children(value, &mut pending);
    }
    false
}

fn push_referenced_children<'a>(value: &'a Expression<'a>, pending: &mut Vec<&'a Expression<'a>>) {
    match value {
        Expression::CallExpression(call) => {
            pending.push(&call.callee);
            pending.extend(call.arguments.iter().filter_map(|arg| arg.as_expression()));
        }
        Expression::NewExpression(expr) => {
            pending.push(&expr.callee);
            pending.extend(expr.arguments.iter().filter_map(|arg| arg.as_expression()));
        }
        Expression::ArrayExpression(array) => push_array_children(array, pending),
        Expression::ObjectExpression(object) => push_object_children(object, pending),
        Expression::StaticMemberExpression(member) => pending.push(&member.object),
        Expression::ComputedMemberExpression(member) => {
            pending.extend([&member.object, &member.expression]);
        }
        Expression::ConditionalExpression(choice) => {
            pending.extend([&choice.test, &choice.consequent, &choice.alternate]);
        }
        Expression::LogicalExpression(logical) => {
            pending.extend([&logical.left, &logical.right]);
        }
        Expression::BinaryExpression(binary) => pending.extend([&binary.left, &binary.right]),
        Expression::UnaryExpression(unary) => pending.push(&unary.argument),
        Expression::TemplateLiteral(template) => pending.extend(&template.expressions),
        Expression::SequenceExpression(seq) => pending.extend(&seq.expressions),
        Expression::AwaitExpression(expr) => pending.push(&expr.argument),
        Expression::TaggedTemplateExpression(tagged) => {
            pending.push(&tagged.tag);
            pending.extend(&tagged.quasi.expressions);
        }
        Expression::ChainExpression(chain) => push_chain_children(&chain.expression, pending),
        _ => {}
    }
}

fn push_array_children<'a>(
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) {
    for element in &array.elements {
        match element {
            ArrayExpressionElement::SpreadElement(spread) => pending.push(&spread.argument),
            other => pending.extend(other.as_expression()),
        }
    }
}

fn push_object_children<'a>(
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => {
                if prop.key.is_computed() {
                    pending.extend(prop.key.as_expression());
                }
                pending.push(&prop.value);
            }
            ObjectPropertyKind::SpreadProperty(spread) => pending.push(&spread.argument),
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
}

fn push_chain_children<'a>(chain: &'a ChainElement<'a>, pending: &mut Vec<&'a Expression<'a>>) {
    match chain {
        ChainElement::CallExpression(call) => {
            pending.push(&call.callee);
            pending.extend(call.arguments.iter().filter_map(|arg| arg.as_expression()));
        }
        ChainElement::StaticMemberExpression(member) => pending.push(&member.object),
        ChainElement::ComputedMemberExpression(member) => {
            pending.extend([&member.object, &member.expression]);
        }
        _ => {}
    }
}

pub(super) fn is_safe_console_log(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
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
                .is_some_and(|expr| is_static_initializer(expr, scope))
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
