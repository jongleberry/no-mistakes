use super::{Ctes, SingleOutput};
use crate::fx::FxHashMap;
use sqlparser::ast::{Cte, TableFactor, TableWithJoins};
use std::cell::{Cell, RefCell};

const MAX_CTE_LAYOUT_VISITS: usize = 512;

#[derive(Hash, PartialEq, Eq)]
pub(super) struct LayoutKey {
    definition: *const Cte,
    enclosing: Vec<ScopeKey>,
}

#[derive(Hash, PartialEq, Eq)]
struct ScopeKey {
    local: *const [Cte],
    relations: *const [TableWithJoins],
    before: Option<*const TableFactor>,
}

pub(super) type Layouts<T> = RefCell<FxHashMap<LayoutKey, Option<T>>>;

#[derive(Default)]
pub(in crate::output_label) struct LayoutCache {
    visits: Cell<usize>,
    pub(super) output: Layouts<SingleOutput>,
    pub(super) columns: Layouts<Vec<String>>,
}

impl LayoutCache {
    pub(super) fn take_visit(&self) -> bool {
        let visits = self.visits.get();
        if visits == MAX_CTE_LAYOUT_VISITS {
            return false;
        }
        self.visits.set(visits + 1);
        true
    }
}

impl LayoutKey {
    pub(super) fn nonrecursive(definition: &Cte, owner: &Ctes<'_>) -> Option<Self> {
        let mut enclosing = Vec::new();
        for scope in std::iter::successors(owner.parent, |scope| scope.parent) {
            if scope.recursive {
                return None;
            }
            enclosing.push(ScopeKey {
                local: std::ptr::from_ref(scope.local),
                relations: std::ptr::from_ref(scope.relations),
                before: scope.before.map(std::ptr::from_ref),
            });
        }
        (!owner.recursive).then(|| Self {
            definition: std::ptr::from_ref(definition),
            enclosing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{LayoutCache, MAX_CTE_LAYOUT_VISITS};

    #[test]
    fn take_visit_stays_exhausted_at_the_inference_limit() {
        let cache = LayoutCache::default();
        for _ in 0..MAX_CTE_LAYOUT_VISITS {
            assert!(cache.take_visit());
        }
        assert!(!cache.take_visit());
        assert!(!cache.take_visit());
    }
}
