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
    /// stays known; props written after the spread are unaffected. A run that is
    /// not strict still has to know which builders the object may hold, so it
    /// keeps a stand-in for them there, which cannot be read.
    pub(super) fn unknown_props(&self, object: &mut Obj, path: &mut Path) {
        object.open = true;
        for (_, value) in &mut object.props {
            let mut held = Vec::new();
            builders_in(value, &mut held);
            *value = Val::Unknown;
            if !self.strict && !held.is_empty() {
                *value = path.lend(empty_sql());
                if let Some(stand_in) = path.heap.last_mut() {
                    stand_in.stands_for = held;
                }
            }
        }
    }
}

impl Path {
    /// Forgets the text of every builder that `value` is, holds or stands for.
    pub(super) fn lose(&mut self, value: &Val) {
        let mut reached = Vec::new();
        builders_in(value, &mut reached);
        while let Some(id) = reached.pop() {
            self.heap[id].lost = true;
            reached.extend(&self.heap[id].stands_for);
        }
    }

    /// What this helper did to the builders it was `given`, each with the index
    /// of the parameter that brought it.
    pub(super) fn suffixes(&self, given: &[(usize, usize)]) -> Vec<(usize, Option<RecoveredSql>)> {
        let changed = given.iter().filter(|(_, id)| {
            let heap = &self.heap[*id];
            heap.lost || !heap.lent
        });
        changed
            .map(|(param, id)| {
                let heap = &self.heap[*id];
                (*param, (!heap.lost).then(|| heap.text.clone()))
            })
            .collect()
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

/// The heap index of the builder a value is, or of each it holds at any depth.
pub(super) fn builders_in(value: &Val, found: &mut Vec<usize>) {
    match value {
        Val::Sql(id) => found.push(*id),
        Val::Arr(items) => items.iter().for_each(|item| builders_in(item, found)),
        Val::Obj(object) => {
            let props = object.props.iter();
            props.for_each(|(_, value)| builders_in(value, found));
        }
        _ => {}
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
