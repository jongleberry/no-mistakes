use super::coercion::is_static_read;
use super::scope::{is_process_env_prop, literal_key, Scope};
use super::source::{resolve_source, resolve_source_in_scope, safe_read};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::ExprMap;
use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use std::collections::BTreeSet;

pub(super) fn is_known_primitive(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    let value = unwrap_ts_wrappers(expression);
    let address = std::ptr::from_ref(value) as usize;
    if !seen.insert(address) {
        return false;
    }
    let result = is_known_primitive_inner(value, scope, seen);
    seen.remove(&address);
    result
}

fn is_known_primitive_inner(
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    if is_process_env_prop(value, scope) {
        return true;
    }
    match value {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_) => true,
        Expression::Identifier(id) => identifier_is_primitive(id.name.as_str(), scope, seen),
        Expression::StaticMemberExpression(member) => {
            member_is_primitive(value, &member.object, scope, seen)
        }
        Expression::ComputedMemberExpression(member) => {
            literal_key(&member.expression).is_some()
                && member_is_primitive(value, &member.object, scope, seen)
        }
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .all(|inner| is_known_primitive(inner, scope, seen)),
        Expression::UnaryExpression(unary) => unary_is_primitive(unary, scope, seen),
        Expression::BinaryExpression(binary) => binary_is_primitive(binary, scope, seen),
        Expression::LogicalExpression(logical) => {
            is_known_primitive(&logical.left, scope, seen)
                && is_known_primitive(&logical.right, scope, seen)
        }
        Expression::ConditionalExpression(choice) => {
            is_static_read(&choice.test, scope, false, seen)
                && is_known_primitive(&choice.consequent, scope, seen)
                && is_known_primitive(&choice.alternate, scope, seen)
        }
        _ => false,
    }
}

fn member_is_primitive(
    value: &Expression<'_>,
    object: &Expression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    safe_read(value, scope)
        && is_static_read(object, scope, false, seen)
        && (is_array_length(value, scope)
            || resolve_source_in_scope(value, scope).is_some_and(|(resolved, in_local)| {
                if in_local {
                    is_known_primitive(resolved, scope, seen)
                } else {
                    let empty = ExprMap::new();
                    is_known_primitive(resolved, scope.in_outer(&empty), seen)
                }
            }))
}

fn identifier_is_primitive(name: &str, scope: Scope<'_, '_>, seen: &mut BTreeSet<usize>) -> bool {
    if name == "undefined" && !scope.shadows("undefined") {
        return true;
    }
    if let Some(expr) = scope.local.get(name) {
        return is_known_primitive(expr, scope, seen);
    }
    if scope.is_locally_shadowed(name)
        || scope.is_outer_reassigned(name)
        || (name == "process" && scope.outer_shadows_process())
        || (name == "undefined" && scope.outer_shadows_undefined())
    {
        return false;
    }
    let empty = ExprMap::new();
    let outer_scope = scope.in_outer(&empty);
    scope
        .outer
        .get(name)
        .is_some_and(|expr| is_known_primitive(expr, outer_scope, seen))
}

fn unary_is_primitive(
    unary: &oxc_ast::ast::UnaryExpression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    match unary.operator {
        UnaryOperator::Typeof | UnaryOperator::LogicalNot | UnaryOperator::Void => {
            is_static_read(&unary.argument, scope, false, seen)
        }
        UnaryOperator::UnaryPlus | UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => {
            is_known_primitive(&unary.argument, scope, seen)
        }
        UnaryOperator::Delete => false,
    }
}

fn binary_is_primitive(
    binary: &oxc_ast::ast::BinaryExpression<'_>,
    scope: Scope<'_, '_>,
    seen: &mut BTreeSet<usize>,
) -> bool {
    match binary.operator {
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {
            is_static_read(&binary.left, scope, false, seen)
                && is_static_read(&binary.right, scope, false, seen)
        }
        BinaryOperator::In | BinaryOperator::Instanceof => false,
        _ => {
            is_known_primitive(&binary.left, scope, seen)
                && is_known_primitive(&binary.right, scope, seen)
        }
    }
}

fn is_array_length(value: &Expression<'_>, scope: Scope<'_, '_>) -> bool {
    let object = match value {
        Expression::StaticMemberExpression(member) if member.property.name == "length" => {
            &member.object
        }
        Expression::ComputedMemberExpression(member)
            if literal_key(&member.expression).as_deref() == Some("length") =>
        {
            &member.object
        }
        _ => return false,
    };
    matches!(
        resolve_source(object, scope),
        Some(Expression::ArrayExpression(_))
    )
}
