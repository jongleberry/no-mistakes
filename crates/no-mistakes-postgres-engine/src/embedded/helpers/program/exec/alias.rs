//! Builders reached through objects, arrays and calls: twice, only lent, or lost.

use super::val::{empty_sql, Obj, Path, Val};
use super::Machine;
use crate::embedded::helpers::split::compose;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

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

    /// A spread of unknown keys may override any earlier prop, so none of them
    /// stays known; props written after the spread are unaffected.
    pub(super) fn unknown_props(&self, object: &mut Obj) {
        object.open = true;
        for (_, value) in &mut object.props {
            *value = self.unknown(&[&*value]);
        }
    }

    /// A value that is not known, and may be any of `values`. Builds
    /// [`Val::Hidden`] in every run when any input may hold SQL, so tags never
    /// bind it as a plain value and skipped calls know which builders it may
    /// reach.
    pub(super) fn unknown(&self, values: &[&Val]) -> Val {
        if !values.iter().any(|value| may_hold_sql(value)) {
            return Val::Unknown;
        }
        let mut held = Vec::new();
        for value in values {
            builders_in(value, &mut held);
        }
        Val::Hidden(held)
    }
}

impl Path {
    /// Forgets the text of every builder that `value` is, holds or may be.
    pub(super) fn lose(&mut self, value: &Val) {
        let mut reached = Vec::new();
        builders_in(value, &mut reached);
        for id in reached {
            self.heap[id].lost = true;
        }
    }

    /// A value that a callee returned and that may hold any builder it was given
    /// at `params`, or one of its own.
    pub(super) fn returned_holder(&mut self, values: &[Val], params: &[usize]) -> Val {
        let mut held = vec![self.hidden_slot()];
        for value in params.iter().filter_map(|index| values.get(*index)) {
            builders_in(value, &mut held);
        }
        Val::Hidden(held)
    }

    /// Applies [`super::Outcome::suffixes`] to the values the callee was given.
    pub(super) fn append_suffixes(
        &mut self,
        values: &[Val],
        suffixes: Vec<(usize, Option<RecoveredSql>)>,
    ) {
        for (index, suffix) in suffixes {
            match (values.get(index), suffix) {
                (Some(Val::Sql(id)), Some(suffix)) => {
                    let base = std::mem::replace(&mut self.heap[*id].text, empty_sql());
                    self.heap[*id].text = compose([base, suffix]).unwrap_or_else(empty_sql);
                }
                (Some(value), None) => self.lose(value),
                _ => {}
            }
        }
    }
}

/// Whether a value may be SQL, or hold it at any depth. [`Val::Unknown`] is what
/// a run that is not strict assumes to be a scalar.
pub(super) fn may_hold_sql(value: &Val) -> bool {
    match value {
        Val::Sql(_) | Val::Hidden(_) | Val::Free => true,
        Val::Arr(items) => items.iter().any(may_hold_sql),
        Val::Obj(object) => object.props.iter().any(|(_, value)| may_hold_sql(value)),
        Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => false,
        Val::Unknown | Val::Scalar | Val::Plain | Val::ScalarArray => false,
    }
}

/// The heap index of each builder a value is, may be, or holds at any depth.
pub(super) fn builders_in(value: &Val, found: &mut Vec<usize>) {
    match value {
        Val::Sql(id) => found.push(*id),
        Val::Hidden(builders) => found.extend(builders),
        Val::Arr(items) => items.iter().for_each(|item| builders_in(item, found)),
        Val::Obj(object) => {
            let props = object.props.iter();
            props.for_each(|(_, value)| builders_in(value, found));
        }
        Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => {}
        Val::Unknown | Val::Scalar | Val::Plain | Val::Free | Val::ScalarArray => {}
    }
}

/// Whether a value is or may be a lent builder, or holds one at any depth.
fn lends(value: &Val, path: &Path) -> bool {
    let mut held = Vec::new();
    builders_in(value, &mut held);
    held.iter().any(|id| path.heap[*id].lent)
}

#[cfg(test)]
#[path = "alias_tests.rs"]
mod tests;
