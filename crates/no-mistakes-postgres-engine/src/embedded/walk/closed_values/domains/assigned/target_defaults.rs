//! Defaulted positions of an assignment target: each supplies its own
//! object whatever the source holds, exactly as the declaration form does.

use super::assignment_shares::share_target_names;
use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault, Expression};

/// A defaulted assignment position supplies its own object whatever the
/// source holds, exactly as the declaration form does: the names it binds
/// share the default's sources at any depth of the target.
pub(super) fn note_target_defaulted_shares(scan: &mut Assigned, target: &AssignmentTarget<'_>) {
    match target {
        AssignmentTarget::ObjectAssignmentTarget(object) => {
            use oxc_ast::ast::AssignmentTargetProperty as Property;
            for property in &object.properties {
                match property {
                    Property::AssignmentTargetPropertyIdentifier(identifier) => {
                        // The shorthand form binds only its own name.
                        if let Some(init) = &identifier.init {
                            let mut shared = Vec::new();
                            collect_shared(init, &mut shared);
                            for source in shared {
                                scan.note_share(identifier.binding.name.as_str(), &source);
                            }
                        }
                    }
                    Property::AssignmentTargetPropertyProperty(property) => {
                        note_maybe_default(scan, &property.binding);
                    }
                }
            }
            if let Some(rest) = &object.rest {
                note_target_defaulted_shares(scan, &rest.target);
            }
        }
        AssignmentTarget::ArrayAssignmentTarget(array) => {
            for element in &array.elements {
                if let Some(element) = element.as_assignment_target_maybe_default() {
                    note_maybe_default(scan, element);
                }
            }
            if let Some(rest) = &array.rest {
                note_target_defaulted_shares(scan, &rest.target);
            }
        }
        _ => {}
    }
}

fn note_maybe_default(scan: &mut Assigned, target: &AssignmentTargetMaybeDefault<'_>) {
    match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
            share_default(scan, &default.binding, &default.init);
            note_target_defaulted_shares(scan, &default.binding);
        }
        _ => {
            if let Some(target) = target.as_assignment_target() {
                note_target_defaulted_shares(scan, target);
            }
        }
    }
}

/// Every name a defaulted target position binds may hold the default's own
/// object when the source position is absent or undefined.
fn share_default(scan: &mut Assigned, target: &AssignmentTarget<'_>, init: &Expression<'_>) {
    let mut shared = Vec::new();
    collect_shared(init, &mut shared);
    share_target_names(scan, target, &shared);
}
