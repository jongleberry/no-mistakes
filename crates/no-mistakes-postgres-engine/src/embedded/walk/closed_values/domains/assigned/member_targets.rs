//! Member-valued destructuring targets: storing into one shares the
//! receiver exactly as a direct member assignment does.

use super::assignment_shares::target_through_default;
use super::Assigned;
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault};

/// A member target stores the sources behind its receiver exactly as a
/// direct member assignment does, so the receiver chain's roots share them
/// too — at any depth of the target, exactly as the names rebind.
pub(super) fn note_member_target_shares(
    scan: &mut Assigned,
    target: &AssignmentTarget<'_>,
    shared: &[String],
) {
    use oxc_ast::ast::AssignmentTargetProperty as Property;
    match target {
        AssignmentTarget::ObjectAssignmentTarget(object) => {
            for property in &object.properties {
                if let Property::AssignmentTargetPropertyProperty(property) = property {
                    note_member_maybe_shares(scan, &property.binding, shared);
                }
            }
            if let Some(rest) = &object.rest {
                note_member_target_shares(scan, &rest.target, shared);
            }
        }
        AssignmentTarget::ArrayAssignmentTarget(array) => {
            for element in &array.elements {
                if let Some(element) = element.as_assignment_target_maybe_default() {
                    note_member_maybe_shares(scan, element, shared);
                }
            }
            if let Some(rest) = &array.rest {
                note_member_target_shares(scan, &rest.target, shared);
            }
        }
        simple => {
            if let Some(member) = simple
                .as_simple_assignment_target()
                .and_then(super::targets::target_member)
            {
                let mut roots = Vec::new();
                super::root_names::write_root_names(member.object(), &mut roots);
                for root in roots {
                    for source in shared {
                        scan.note_share(&root, source);
                    }
                }
            }
        }
    }
}

fn note_member_maybe_shares(
    scan: &mut Assigned,
    target: &AssignmentTargetMaybeDefault<'_>,
    shared: &[String],
) {
    if let Some(target) = target_through_default(target) {
        note_member_target_shares(scan, target, shared);
    }
}
