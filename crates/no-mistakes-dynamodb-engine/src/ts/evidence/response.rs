use super::unwrap_ast;
use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, Expression, ObjectPropertyKind};

// Later properties win. A computed key or a different spread can overwrite
// the cursor, so only keep the binding when the last possible source is self.
pub(super) fn preserves_cursor(assignment: &AssignmentExpression<'_>, name: &str) -> bool {
    let Expression::ObjectExpression(obj) = unwrap_ast(&assignment.right) else {
        return false;
    };
    if assignment.operator != AssignmentOperator::Assign {
        return false;
    }
    for prop in obj.properties.iter().rev() {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                return matches!(unwrap_ast(&spread.argument), Expression::Identifier(id) if id.name == name);
            }
            ObjectPropertyKind::MethodProperty(_) => return false,
            ObjectPropertyKind::ObjectProperty(p) => {
                if !matches!(p.key.static_name().as_ref().and_then(|key| key.as_str()), Some(key) if !matches!(key, "LastEvaluatedKey" | "UnprocessedItems" | "UnprocessedKeys"))
                {
                    return false;
                }
            }
        }
    }
    false
}
