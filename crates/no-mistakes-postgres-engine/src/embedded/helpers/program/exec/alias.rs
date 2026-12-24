//! One builder reachable through two arguments of a call.

use super::val::{Path, Val};

/// Whether the callee's appends to one argument would show in another one. A
/// builder inside an object or array is lent as a copy of its text, so it may
/// not also be handed over to append to.
pub(super) fn repeats_builder(values: &[Val], path: &Path) -> bool {
    let direct = |index: usize, id: usize| {
        let earlier = &values[..index];
        earlier.contains(&Val::Sql(id))
            || !path.heap[id].lent && values.iter().any(|value| holds(value, id))
    };
    values.iter().enumerate().any(|(index, value)| match value {
        Val::Sql(id) => direct(index, *id),
        _ => false,
    })
}

/// Whether an object or array holds the builder at any depth.
fn holds(value: &Val, id: usize) -> bool {
    let inside = |value: &Val| *value == Val::Sql(id) || holds(value, id);
    match value {
        Val::Arr(items) => items.iter().any(inside),
        Val::Obj(object) => object.props.iter().any(|(_, value)| inside(value)),
        _ => false,
    }
}
