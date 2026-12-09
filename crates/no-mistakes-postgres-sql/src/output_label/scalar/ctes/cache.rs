use super::{ActiveCte, Ctes, SingleOutput};
use crate::fx::FxHashMap;
use sqlparser::ast::{Cte, TableFactor, TableWithJoins};
use std::cell::{Cell, RefCell};

const MAX_LAYOUT_VISITS: usize = 512;

#[derive(Hash, PartialEq, Eq)]
pub(in crate::output_label::scalar) struct LayoutKey {
    definition: LayoutDefinition,
    enclosing: Vec<ScopeKey>,
    active: Vec<*const Cte>,
}

#[derive(Hash, PartialEq, Eq)]
enum LayoutDefinition {
    Cte(*const Cte),
    Derived(*const TableFactor),
    Join(*const TableWithJoins),
}

#[derive(Hash, PartialEq, Eq)]
struct ScopeKey {
    local: *const [Cte],
    relations: *const [TableWithJoins],
    before: Option<*const TableFactor>,
}

pub(in crate::output_label::scalar) type Layouts<T> = RefCell<FxHashMap<LayoutKey, Option<T>>>;

#[derive(Default)]
pub(in crate::output_label) struct LayoutCache {
    visits: Cell<usize>,
    pub(in crate::output_label::scalar) output: Layouts<SingleOutput>,
    pub(in crate::output_label::scalar) columns: Layouts<Vec<Option<String>>>,
}

impl LayoutCache {
    pub(in crate::output_label::scalar) fn infer<T: Clone>(
        &self,
        layouts: &Layouts<T>,
        key: Option<LayoutKey>,
        visit: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if let Some(cached) = key
            .as_ref()
            .and_then(|key| layouts.borrow().get(key).cloned())
        {
            return cached;
        }
        if !self.take_visit() {
            return None;
        }
        let value = visit();
        if let Some(key) = key {
            layouts.borrow_mut().insert(key, value.clone());
        }
        value
    }

    fn take_visit(&self) -> bool {
        let visits = self.visits.get();
        if visits == MAX_LAYOUT_VISITS {
            return false;
        }
        self.visits.set(visits + 1);
        true
    }
}

impl LayoutKey {
    pub(super) fn cte(definition: &Cte, owner: &Ctes<'_>, reference: &Ctes<'_>) -> Option<Self> {
        Self::scoped(
            LayoutDefinition::Cte(definition),
            owner.parent,
            reference.active,
        )
    }

    pub(in crate::output_label::scalar) fn derived(
        factor: &TableFactor,
        visible: &Ctes<'_>,
    ) -> Option<Self> {
        Self::scoped(
            LayoutDefinition::Derived(factor),
            Some(visible),
            visible.active,
        )
    }

    pub(in crate::output_label::scalar) fn join(
        table: &TableWithJoins,
        visible: &Ctes<'_>,
    ) -> Option<Self> {
        Self::scoped(LayoutDefinition::Join(table), Some(visible), visible.active)
    }

    fn scoped(
        definition: LayoutDefinition,
        visible: Option<&Ctes<'_>>,
        active: Option<&ActiveCte<'_>>,
    ) -> Option<Self> {
        let mut enclosing = Vec::new();
        for scope in std::iter::successors(visible, |scope| scope.parent) {
            enclosing.push(ScopeKey {
                local: std::ptr::from_ref(scope.local),
                relations: std::ptr::from_ref(scope.relations),
                before: scope.before.map(std::ptr::from_ref),
            });
        }
        Some(Self {
            definition,
            enclosing,
            active: std::iter::successors(active, |active| active.previous)
                .filter(|active| active.recursive)
                .map(|active| std::ptr::from_ref(active.definition))
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests;
