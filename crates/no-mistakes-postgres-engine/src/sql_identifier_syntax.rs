//! Syntax shared by SQL identifier analysis and executor freeze tracking.
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, SimpleAssignmentTarget};

pub mod freeze;
pub mod helper_recovery;

pub type Span = (u32, u32);
pub fn span(value: oxc_span::Span) -> Span {
    (value.start, value.end)
}

pub fn chain(expression: &Expression<'_>) -> Option<(Span, Vec<String>)> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => Some((span(id.span), vec![id.name.to_string()])),
        Expression::StaticMemberExpression(value) => {
            let (root, mut parts) = chain(&value.object)?;
            parts.push(value.property.name.to_string());
            Some((root, parts))
        }
        Expression::ComputedMemberExpression(value) => {
            let Expression::StringLiteral(key) = unwrap_ts_wrappers(&value.expression) else {
                return None;
            };
            let (root, mut parts) = chain(&value.object)?;
            parts.push(no_mistakes_ts_facts::ast::js_literal(key).into_owned());
            Some((root, parts))
        }
        _ => None,
    }
}

// A computed key is read, not written: seen[executor] mutates only seen.
pub fn assignment_root(target: &SimpleAssignmentTarget<'_>) -> Option<Span> {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => Some(span(id.span)),
        SimpleAssignmentTarget::StaticMemberExpression(value) => chain(&value.object).map(|v| v.0),
        SimpleAssignmentTarget::ComputedMemberExpression(value) => {
            chain(&value.object).map(|v| v.0)
        }
        SimpleAssignmentTarget::TSAsExpression(value) => chain(&value.expression).map(|v| v.0),
        SimpleAssignmentTarget::TSSatisfiesExpression(value) => {
            chain(&value.expression).map(|v| v.0)
        }
        SimpleAssignmentTarget::TSNonNullExpression(value) => chain(&value.expression).map(|v| v.0),
        SimpleAssignmentTarget::TSTypeAssertion(value) => chain(&value.expression).map(|v| v.0),
        _ => None,
    }
}
