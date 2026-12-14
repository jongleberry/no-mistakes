use super::primitive::is_known_primitive;
use super::scope::{is_process_env_prop, literal_key, Scope};
use super::source::safe_read;
use super::{push_array_elements, push_object_properties};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use std::collections::BTreeSet;

enum Work<'a> {
    Node(&'a Expression<'a>),
    Exit(usize),
}

pub(super) fn is_static_read(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
    allow_sparse: bool,
    seen: &mut BTreeSet<usize>,
) -> bool {
    let mut pending = vec![Work::Node(expression)];
    while let Some(item) = pending.pop() {
        let Work::Node(raw) = item else {
            if let Work::Exit(address) = item {
                seen.remove(&address);
            }
            continue;
        };
        let value = unwrap_ts_wrappers(raw);
        let address = std::ptr::from_ref(value) as usize;
        if !seen.insert(address) {
            cleanup_pending(pending, seen);
            return false;
        }
        pending.push(Work::Exit(address));
        let mut children = Vec::new();
        let ok = safe_read(value, scope)
            && match value {
                Expression::Identifier(_)
                | Expression::ArrowFunctionExpression(_)
                | Expression::FunctionExpression(_) => true,
                literal if literal.is_literal() => true,
                Expression::ArrayExpression(array) => {
                    push_array_elements(array, scope, allow_sparse, &mut children)
                }
                Expression::ObjectExpression(object) => {
                    push_object_properties(object, scope, &mut children)
                }
                Expression::ConditionalExpression(choice) => {
                    children.extend([&choice.test, &choice.consequent, &choice.alternate]);
                    true
                }
                Expression::LogicalExpression(logical) => {
                    children.extend([&logical.left, &logical.right]);
                    true
                }
                Expression::BinaryExpression(binary) => {
                    push_binary(binary, scope, &mut children, seen)
                }
                Expression::TemplateLiteral(template) => template
                    .expressions
                    .iter()
                    .all(|expr| is_known_primitive(expr, scope, seen)),
                Expression::StaticMemberExpression(member)
                    if !is_process_env_prop(value, scope) =>
                {
                    children.push(&member.object);
                    true
                }
                Expression::StaticMemberExpression(_) => true,
                Expression::ComputedMemberExpression(_) if is_process_env_prop(value, scope) => {
                    true
                }
                Expression::ComputedMemberExpression(member)
                    if literal_key(&member.expression).is_some() =>
                {
                    children.push(&member.object);
                    true
                }
                Expression::UnaryExpression(unary) => {
                    unary_allowed(unary, scope, &mut children, seen)
                }
                _ => false,
            };
        if !ok {
            cleanup_pending(pending, seen);
            return false;
        }
        pending.extend(children.into_iter().map(Work::Node));
    }
    true
}

fn cleanup_pending(pending: Vec<Work<'_>>, seen: &mut BTreeSet<usize>) {
    for item in pending {
        if let Work::Exit(address) = item {
            seen.remove(&address);
        }
    }
}

fn push_binary<'a>(
    binary: &'a oxc_ast::ast::BinaryExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    match binary.operator {
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {
            pending.extend([&binary.left, &binary.right]);
            true
        }
        BinaryOperator::In | BinaryOperator::Instanceof => false,
        _ => {
            is_known_primitive(&binary.left, scope, seen)
                && is_known_primitive(&binary.right, scope, seen)
        }
    }
}

fn unary_allowed<'a>(
    unary: &'a oxc_ast::ast::UnaryExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    match unary.operator {
        UnaryOperator::Typeof | UnaryOperator::LogicalNot | UnaryOperator::Void => {
            pending.push(&unary.argument);
            true
        }
        UnaryOperator::UnaryPlus | UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => {
            is_known_primitive(&unary.argument, scope, seen)
        }
        UnaryOperator::Delete => false,
    }
}
