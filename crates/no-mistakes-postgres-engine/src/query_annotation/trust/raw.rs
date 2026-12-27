use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, SimpleAssignmentTarget};

fn key<'a>(value: &'a Expression<'_>) -> &'a str {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(name) => name.value.as_str().unwrap_or("*"),
        _ => "*",
    }
}

// A dynamic property may replace any subtree beneath the last known prefix.
fn path<'a>(mut object: &'a Expression<'a>, leaf: &'a str) -> Option<String> {
    let mut keys = vec![leaf];
    loop {
        match unwrap_ts_wrappers(object) {
            Expression::Identifier(id) => {
                let mut path = id.name.to_string();
                for key in keys.into_iter().rev() {
                    path.push('.');
                    path.push_str(key);
                    if key == "*" {
                        break;
                    }
                }
                return Some(path);
            }
            Expression::StaticMemberExpression(member) => {
                keys.push(member.property.name.as_str());
                object = &member.object;
            }
            Expression::ComputedMemberExpression(member) => {
                keys.push(key(&member.expression));
                object = &member.object;
            }
            _ => return None,
        }
    }
}

pub(super) fn target(value: &SimpleAssignmentTarget<'_>) -> Option<String> {
    match value {
        SimpleAssignmentTarget::StaticMemberExpression(value) => {
            path(&value.object, value.property.name.as_str())
        }
        SimpleAssignmentTarget::ComputedMemberExpression(value) => {
            path(&value.object, key(&value.expression))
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
        Expression::ComputedMemberExpression(value) => path(&value.object, key(&value.expression)),
        _ => None,
    }
}
