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

    /// A value that is not known, and may be any of `values`. A run that is not
    /// strict still has to know which builders that includes, because a call it
    /// skips may change them.
    pub(super) fn unknown(&self, values: &[&Val]) -> Val {
        let mut held = Vec::new();
        for value in values {
            builders_in(value, &mut held);
        }
        if self.strict || held.is_empty() {
            Val::Unknown
        } else {
            Val::Hidden(held)
        }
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

    /// Whether a call that was not run could reach one of the builders.
    pub(super) fn lost(&self, builders: &[usize]) -> bool {
        builders.iter().any(|id| self.heap[*id].lost)
    }

    /// What this helper did to the builders it was `given`, each with the index
    /// of the parameter that brought it. One that is returned as an unknown value
    /// counts as lost, because the caller cannot tell what it got.
    pub(super) fn suffixes(&self, given: &[(usize, usize)]) -> Vec<(usize, Option<RecoveredSql>)> {
        let returned = match &self.returned {
            Some(Val::Hidden(builders)) => builders.as_slice(),
            _ => &[],
        };
        let suffix = |(param, id): &(usize, usize)| {
            let heap = &self.heap[*id];
            if heap.lost || returned.contains(id) {
                return Some((*param, None));
            }
            let text = heap.param.is_some().then(|| heap.text.clone())?;
            Some((*param, Some(text)))
        };
        given.iter().filter_map(suffix).collect()
    }

    /// Applies a callee's [`Self::suffixes`] to the values it was called with.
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
        _ => {}
    }
}

/// Whether a value is or may be a lent builder, or holds one at any depth.
fn lends(value: &Val, path: &Path) -> bool {
    let mut held = Vec::new();
    builders_in(value, &mut held);
    held.iter().any(|id| path.heap[*id].lent)
}
