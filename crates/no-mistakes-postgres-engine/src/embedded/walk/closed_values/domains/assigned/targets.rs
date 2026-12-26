//! The member expressions writes pass through, behind any TS wrapping.

/// The member expression a simple assignment target writes through, behind
/// any TS wrapping.
pub(super) fn target_member<'b, 'a>(
    target: &'b oxc_ast::ast::SimpleAssignmentTarget<'a>,
) -> Option<&'b oxc_ast::ast::MemberExpression<'a>> {
    use oxc_ast::ast::SimpleAssignmentTarget as Target;
    let wrapped = match target {
        Target::AssignmentTargetIdentifier(_) => return None,
        Target::TSAsExpression(value) => Some(&value.expression),
        Target::TSSatisfiesExpression(value) => Some(&value.expression),
        Target::TSNonNullExpression(value) => Some(&value.expression),
        Target::TSTypeAssertion(value) => Some(&value.expression),
        _ => None,
    };
    match wrapped {
        Some(expression) => expression.get_inner_expression().as_member_expression(),
        None => target.as_member_expression(),
    }
}

use super::Assigned;
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty};

impl Assigned {
    /// Every member-write root inside an assignment target, including the
    /// targets nested in destructuring patterns: `({ filter: options.filter }
    /// = ...)` writes the object behind `options` exactly as a direct member
    /// assignment does, so the capture scan records it the same way.
    pub(super) fn note_target_roots(&mut self, target: &AssignmentTarget<'_>) {
        if let Some(member) = target.as_simple_assignment_target().and_then(target_member) {
            self.note_member_write_root(member.object());
        }
        match target {
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        // An identifier property binds a plain name, never a
                        // member, so only property targets can write objects.
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(_) => {}
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                            self.note_maybe_default_roots(&property.binding);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.note_target_roots(&rest.target);
                }
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for element in &array.elements {
                    if let Some(target) = element.as_assignment_target_maybe_default() {
                        self.note_maybe_default_roots(target);
                    }
                }
                if let Some(rest) = &array.rest {
                    self.note_target_roots(&rest.target);
                }
            }
            _ => {}
        }
    }

    fn note_maybe_default_roots(&mut self, target: &AssignmentTargetMaybeDefault<'_>) {
        match target {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
                self.note_target_roots(&default.binding);
            }
            _ => {
                if let Some(target) = target.as_assignment_target() {
                    self.note_target_roots(target);
                }
            }
        }
    }
}

use super::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

impl Assigned {
    /// A call may mutate the objects it reaches exactly as an explicit member
    /// write does: a method call on the object itself, and — for a member
    /// callee like `Object.assign` — every object passed into it. Bare-callee
    /// calls stay out of it: the helper imports the analysis proves pure are
    /// the common case there, and a local function's own body carries whatever
    /// writes it makes.
    pub(super) fn note_call_escapes(&mut self, call: &CallExpression<'_>) {
        let object = match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ComputedMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        let Some(object) = object else { return };
        self.note_member_write_root(object);
        for argument in &call.arguments {
            if let Some(expression) = argument.as_expression() {
                self.note_member_write_root(expression);
            }
        }
    }
}
