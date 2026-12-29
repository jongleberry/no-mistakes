//! The capture guard for holder reads across a function boundary.

use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::ScopeVisitor;

/// Every name the object behind `name` is shared by, transitively: a copy
/// or a container stores the one object, so a member write through any of
/// them mutates what each of the others reads.
fn alias_component(visitor: &ScopeVisitor<'_>, name: &str) -> Vec<String> {
    let mut component = vec![name.to_string()];
    let mut seen: std::collections::HashSet<String> = std::iter::once(name.to_string()).collect();
    let mut index = 0;
    while index < component.len() {
        let reach = component[index].clone();
        let mut neighbors = Vec::new();
        visitor
            .literal_objects
            .for_each_alias_neighbor(&reach, &mut |name| neighbors.push(name.to_string()));
        for neighbor in neighbors {
            if seen.insert(neighbor.clone()) {
                component.push(neighbor);
            }
        }
        index += 1;
    }
    component
}

/// Calls can invalidate a fragment holder even after its contents became
/// unreadable. A plain parameter or row has no such record.
pub(super) fn has_fragment_holder(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    let recorded = |name: &str| {
        visitor
            .literal_objects
            .holder_entry(&visitor.scopes, name)
            .is_some()
    };
    recorded(name)
        || alias_component(visitor, name)
            .iter()
            .skip(1)
            .any(|alias| recorded(alias))
}

/// Whether a read of `name` here crosses a function boundary into uncertainty:
/// a mutable binding may be replaced, and an object any member write targets —
/// const or not, directly or through a sharing alias — may have been mutated,
/// before the nested function runs.
pub(in crate::embedded::walk) fn capture_uncertain(
    visitor: &ScopeVisitor<'_>,
    name: &str,
    position: u32,
) -> bool {
    (visitor.append_crosses_function(name) || visitor.field_captures(name, position))
        && (visitor
            .literal_objects
            .is_mutable_holder(&visitor.scopes, name)
            || alias_component(visitor, name)
                .iter()
                .any(|alias| visitor.mutates_object(alias, position))
            // A copy declared after the nested function has no walk-order edge
            // when the capture is checked, so the program-wide share scan
            // answers what ordering cannot.
            || visitor.mutates_shared(name, position))
}

/// What a holder read sees. Only the unproven reading is honest when the
/// capture is uncertain; everything else keeps its classification.
pub(in crate::embedded::walk) fn captured_read(
    visitor: &ScopeVisitor<'_>,
    name: &str,
    position: u32,
    held: Option<SiteArg>,
) -> Option<SiteArg> {
    if held.is_some() && capture_uncertain(visitor, name, position) {
        return Some(SiteArg::Hidden);
    }
    held
}
