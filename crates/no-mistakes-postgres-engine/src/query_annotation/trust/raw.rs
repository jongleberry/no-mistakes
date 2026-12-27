use crate::embedded::tags::static_tag;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, SimpleAssignmentTarget};

fn path(object: &Expression<'_>, key: &str) -> Option<String> {
    let (_, parent) = static_tag(object)?;
    Some(format!("{parent}.{key}"))
}

fn computed(object: &Expression<'_>, key: &Expression<'_>) -> Option<String> {
    let key = match unwrap_ts_wrappers(key) {
        Expression::StringLiteral(name) => name.value.as_str()?,
        _ => "*",
    };
    path(object, key)
}

pub(super) fn target(value: &SimpleAssignmentTarget<'_>) -> Option<String> {
    match value {
        SimpleAssignmentTarget::StaticMemberExpression(value) => {
            path(&value.object, value.property.name.as_str())
        }
        SimpleAssignmentTarget::ComputedMemberExpression(value) => {
            computed(&value.object, &value.expression)
        }
        SimpleAssignmentTarget::TSAsExpression(value) => expression(&value.expression),
        SimpleAssignmentTarget::TSSatisfiesExpression(value) => expression(&value.expression),
        SimpleAssignmentTarget::TSNonNullExpression(value) => expression(&value.expression),
        SimpleAssignmentTarget::TSTypeAssertion(value) => expression(&value.expression),
        _ => None,
    }
}
pub(super) fn expression(value: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(value) {
        Expression::StaticMemberExpression(value) => {
            path(&value.object, value.property.name.as_str())
        }
        Expression::ComputedMemberExpression(value) => computed(&value.object, &value.expression),
        _ => None,
    }
}
