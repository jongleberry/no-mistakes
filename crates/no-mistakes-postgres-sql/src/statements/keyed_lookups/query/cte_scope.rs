use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::ident_key;
use sqlparser::ast::Query;

#[derive(Default)]
pub(in crate::statements::keyed_lookups) struct CteScope {
    names: FxHashSet<String>,
    pending: FxHashMap<*const Query, String>,
}

impl CteScope {
    pub(in crate::statements::keyed_lookups) fn new(query: &Query) -> Self {
        let mut scope = Self::default();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = ident_key(&cte.alias.name);
                if with.recursive {
                    scope.names.insert(name);
                } else {
                    scope
                        .pending
                        .insert(std::ptr::from_ref(cte.query.as_ref()), name);
                }
            }
        }
        scope
    }

    pub(in crate::statements::keyed_lookups) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub(in crate::statements::keyed_lookups) fn finish_child(&mut self, query: *const Query) {
        if let Some(name) = self.pending.remove(&query) {
            self.names.insert(name);
        }
    }
}
