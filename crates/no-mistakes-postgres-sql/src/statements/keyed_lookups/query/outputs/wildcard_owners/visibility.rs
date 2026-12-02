use super::WildcardOwners;
use crate::fx::{FxHashMap, FxHashSet};
use sqlparser::ast::{Expr, TableFactor};

#[derive(Default)]
pub(super) struct LocalScope {
    pub(super) has_inputs: bool,
    pub(super) names: FxHashSet<String>,
    pub(super) predicates: FxHashMap<*const Expr, FxHashSet<String>>,
    pub(super) prefixes: FxHashMap<*const TableFactor, FxHashSet<String>>,
}

pub(super) struct SavedInputs {
    factor: *const TableFactor,
    scopes: Vec<LocalScope>,
    depth: usize,
}

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn enter_expression(&mut self, expr: &Expr) {
        let Some(scope) = self.local.last_mut() else {
            return;
        };
        let Some(names) = scope.predicates.remove(&std::ptr::from_ref(expr)) else {
            return;
        };
        let current = LocalScope {
            has_inputs: !names.is_empty(),
            names,
            ..LocalScope::default()
        };
        self.predicates
            .push((std::ptr::from_ref(expr), std::mem::replace(scope, current)));
    }

    pub(in crate::statements::keyed_lookups) fn leave_expression(&mut self, expr: &Expr) {
        if let Some((_, scope)) = self.predicates.pop_if(|(ptr, _)| std::ptr::eq(*ptr, expr)) {
            *self.local.last_mut().unwrap() = scope;
        }
    }

    pub(in crate::statements::keyed_lookups) fn enter_factor(&mut self, factor: &TableFactor) {
        enter_factor(self, factor);
    }

    pub(in crate::statements::keyed_lookups) fn leave_factor(&mut self, factor: &TableFactor) {
        leave_factor(self, factor);
    }
}

fn enter_factor(owners: &mut WildcardOwners, factor: &TableFactor) {
    let pointer = std::ptr::from_ref(factor);
    if matches!(factor, TableFactor::Derived { lateral: false, .. }) {
        let depth = owners
            .queries
            .last()
            .map_or_else(|| owners.local.len().saturating_sub(1), |query| query.depth);
        let scopes = owners.local.split_off(depth);
        owners.saved.push(SavedInputs {
            factor: pointer,
            scopes,
            depth,
        });
        return;
    }
    let Some(scope) = owners.local.last_mut() else {
        return;
    };
    let Some(names) = scope.prefixes.remove(&pointer) else {
        return;
    };
    let depth = owners.local.len() - 1;
    let scopes = owners.local.split_off(depth);
    owners.saved.push(SavedInputs {
        factor: pointer,
        scopes,
        depth,
    });
    owners.local.push(LocalScope {
        has_inputs: !names.is_empty(),
        names,
        ..LocalScope::default()
    });
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias: Some(_),
    } = factor
    {
        owners.enter_chains(std::slice::from_ref(table_with_joins));
    }
}

fn leave_factor(owners: &mut WildcardOwners, factor: &TableFactor) {
    if let Some(saved) = owners
        .saved
        .pop_if(|saved| std::ptr::eq(saved.factor, factor))
    {
        owners.local.truncate(saved.depth);
        owners.local.extend(saved.scopes);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
