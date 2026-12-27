//! The capture guard for holder reads across a function boundary.

use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::ScopeVisitor;

/// Every name the object behind `name` is shared by, transitively: a copy
/// or a container stores the one object, so a member write through any of
/// them mutates what each of the others reads.
fn alias_component(visitor: &ScopeVisitor<'_>, name: &str) -> Vec<String> {
    let mut component = vec![name.to_string()];
    let mut index = 0;
    while index < component.len() {
        let reach = component[index].clone();
        for (_, copy, source) in &visitor.literal_objects.holder_aliases {
            for (from, to) in [(copy, source), (source, copy)] {
                if *from == reach && !component.contains(to) {
                    component.push(to.clone());
                }
            }
        }
        index += 1;
    }
    component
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
    visitor.append_crosses_function(name)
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
