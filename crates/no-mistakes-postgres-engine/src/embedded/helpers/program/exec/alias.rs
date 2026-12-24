//! Builders held in objects and arrays: reachable twice, or only lent.

use super::val::{Obj, Path, Val};
use super::Machine;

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

impl Machine<'_> {
    /// `None` when a run that is not strict reads a fragment its caller lent.
    /// Such a run gets one only in an object with unknown properties, and may
    /// carry that object around but not use what the fragment says.
    pub(super) fn may_read(&self, value: &Val, path: &Path) -> Option<()> {
        (self.strict || !lends(value, path)).then_some(())
    }

    /// The same for an object whose properties an unknown spread may replace:
    /// they stop being known, which would lose the fragment unread.
    pub(super) fn may_replace(&self, object: &Obj, path: &Path) -> Option<()> {
        let mut props = object.props.iter();
        props.try_for_each(|(_, value)| self.may_read(value, path))
    }
}

/// Whether a value is a lent builder, or holds one at any depth.
fn lends(value: &Val, path: &Path) -> bool {
    match value {
        Val::Sql(id) => path.heap[*id].lent,
        Val::Arr(items) => items.iter().any(|item| lends(item, path)),
        Val::Obj(object) => object.props.iter().any(|(_, value)| lends(value, path)),
        _ => false,
    }
}
