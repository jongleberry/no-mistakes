use super::primitive::is_known_primitive;
use super::scope::{is_process_env_prop, literal_key, Scope};
use super::source::safe_read;
use super::{push_array_elements, push_object_properties};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use std::collections::BTreeSet;

pub(super) fn is_static_read(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
    allow_sparse: bool,
) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        let value = unwrap_ts_wrappers(value);
        if !safe_read(value, scope) {
            return false;
        }
        match value {
            Expression::Identifier(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_) => {}
            literal if literal.is_literal() => {}
            Expression::ArrayExpression(array) => {
                if !push_array_elements(array, scope, allow_sparse, &mut pending) {
                    return false;
                }
            }
            Expression::ObjectExpression(object) => {
                if !push_object_properties(object, scope, &mut pending) {
                    return false;
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.test, &choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical) => {
                pending.extend([&logical.left, &logical.right]);
            }
            Expression::BinaryExpression(binary) => {
                if !push_binary(binary, scope, &mut pending) {
                    return false;
                }
            }
            Expression::TemplateLiteral(template) => {
                let mut seen = BTreeSet::new();
                if template
                    .expressions
                    .iter()
                    .any(|expr| !is_known_primitive(expr, scope, &mut seen))
                {
                    return false;
                }
            }
            Expression::StaticMemberExpression(member) if !is_process_env_prop(value, scope) => {
                pending.push(&member.object);
            }
            Expression::StaticMemberExpression(_) => {}
            Expression::ComputedMemberExpression(member) if is_process_env_prop(value, scope) => {}
            Expression::ComputedMemberExpression(member)
                if literal_key(&member.expression).is_some() =>
            {
                pending.push(&member.object);
            }
            Expression::UnaryExpression(unary) if !unary_allowed(unary, scope, &mut pending) => {
                return false;
            }
            Expression::UnaryExpression(_) => {}
            _ => return false,
        }
    }
    true
}

fn push_binary<'a>(
    binary: &'a oxc_ast::ast::BinaryExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    match binary.operator {
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {
            pending.extend([&binary.left, &binary.right]);
            true
        }
        BinaryOperator::In | BinaryOperator::Instanceof => false,
        _ => {
            let mut seen = BTreeSet::new();
            is_known_primitive(&binary.left, scope, &mut seen)
                && is_known_primitive(&binary.right, scope, &mut seen)
        }
    }
}

fn unary_allowed<'a>(
    unary: &'a oxc_ast::ast::UnaryExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    match unary.operator {
        UnaryOperator::Typeof | UnaryOperator::LogicalNot | UnaryOperator::Void => {
            pending.push(&unary.argument);
            true
        }
        UnaryOperator::UnaryPlus | UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => {
            let mut seen = BTreeSet::new();
            is_known_primitive(&unary.argument, scope, &mut seen)
        }
        UnaryOperator::Delete => false,
    }
}
