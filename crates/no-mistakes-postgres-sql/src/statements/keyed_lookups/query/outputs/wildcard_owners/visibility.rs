use super::WildcardOwners;
use crate::fx::{FxHashMap, FxHashSet};
use sqlparser::ast::TableFactor;

#[derive(Default)]
pub(super) struct LocalScope {
    pub(super) has_inputs: bool,
    pub(super) names: FxHashSet<String>,
    pub(super) prefixes: FxHashMap<*const TableFactor, FxHashSet<String>>,
}

pub(super) struct SavedInputs {
    factor: *const TableFactor,
    scopes: Vec<LocalScope>,
    depth: usize,
}

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn enter_factor(&mut self, factor: &TableFactor) {
        let pointer = std::ptr::from_ref(factor);
        if matches!(factor, TableFactor::Derived { lateral: false, .. }) {
            let depth = self
                .queries
                .last()
                .map_or_else(|| self.local.len().saturating_sub(1), |query| query.depth);
            let scopes = self.local.split_off(depth);
            self.saved.push(SavedInputs {
                factor: pointer,
                scopes,
                depth,
            });
            return;
        }
        let Some(scope) = self.local.last_mut() else {
            return;
        };
        let Some(names) = scope.prefixes.remove(&pointer) else {
            return;
        };
        let depth = self.local.len() - 1;
        let scopes = self.local.split_off(depth);
        self.saved.push(SavedInputs {
            factor: pointer,
            scopes,
            depth,
        });
        self.local.push(LocalScope {
            has_inputs: !names.is_empty(),
            names,
            ..LocalScope::default()
        });
        if let TableFactor::NestedJoin {
            table_with_joins,
            alias: Some(_),
        } = factor
        {
            self.enter_chains(std::slice::from_ref(table_with_joins));
        }
    }

    pub(in crate::statements::keyed_lookups) fn leave_factor(&mut self, factor: &TableFactor) {
        if let Some(saved) = self
            .saved
            .pop_if(|saved| std::ptr::eq(saved.factor, factor))
        {
            self.local.truncate(saved.depth);
            self.local.extend(saved.scopes);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
