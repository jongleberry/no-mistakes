//! Object-valued destructuring assignment targets: the keyed positions of
//! an inline object share exactly as the declaration form does.

use super::assignment_shares::{share_target_names, target_identifier, target_through_default};
use super::Assigned;
use oxc_ast::ast::{ObjectAssignmentTarget, ObjectExpression};

pub(super) fn note_object_target_shares(
    scan: &mut Assigned,
    pattern: &ObjectAssignmentTarget<'_>,
    object: &ObjectExpression<'_>,
) {
    use oxc_ast::ast::AssignmentTargetProperty as Property;
    let index = super::keyed_index::KeyedIndex::build(object);
    for property in &pattern.properties {
        let (key, binding) = match property {
            Property::AssignmentTargetPropertyIdentifier(identifier) => {
                (Some(identifier.binding.name.to_string()), None)
            }
            Property::AssignmentTargetPropertyProperty(property) => {
                let key = no_mistakes_ts_facts::ast::property_key_name(&property.name)
                    .map(|key| key.into_owned());
                (key, Some(&property.binding))
            }
        };
        // A computed key the analysis cannot read may name any property:
        // the position may hold whatever any value of the object holds.
        let shared = match &key {
            Some(key) => index.sources(key),
            None => super::pattern_shares::object_sources(object),
        };
        let local = match &binding {
            Some(binding) => target_identifier(binding),
            None => key.as_deref(),
        };
        if let Some(local) = local {
            for source in shared {
                scan.note_share(local, &source);
            }
        } else if let Some(binding) = binding.and_then(target_through_default) {
            // A nested target rebinds names deep inside it: every one may
            // hold what its position supplies, exactly as the declaration
            // form answers.
            share_target_names(scan, binding, &shared);
        }
    }
    // A rest target collects the remaining keys exactly as the declaration
    // form does: which survive is unproven, so every value may be among
    // them.
    let Some(rest) = &pattern.rest else { return };
    let shared = super::pattern_shares::object_sources(object);
    share_target_names(scan, &rest.target, &shared);
}
