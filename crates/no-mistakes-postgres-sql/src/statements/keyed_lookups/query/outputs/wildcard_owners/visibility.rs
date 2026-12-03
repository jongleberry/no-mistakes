use super::bindings::Inputs;
use super::WildcardOwners;
use crate::fx::FxHashMap;
use crate::statements::keyed_lookups::query::cte_scope::CteResolver;
use sqlparser::ast::{Expr, Query, Select, TableFactor};

#[derive(Default)]
pub(super) struct LocalScope {
    pub(super) inputs: Inputs,
    pub(super) predicates: FxHashMap<*const Expr, Inputs>,
    pub(super) prefixes: FxHashMap<*const TableFactor, Inputs>,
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
        let Some(inputs) = scope.predicates.remove(&std::ptr::from_ref(expr)) else {
            return;
        };
        let depth = self.select_depth();
        self.predicates
            .push((std::ptr::from_ref(expr), self.local.split_off(depth)));
        self.local.push(LocalScope {
            inputs,
            ..LocalScope::default()
        });
    }

    pub(in crate::statements::keyed_lookups) fn leave_expression(&mut self, expr: &Expr) {
        if let Some((_, scope)) = self.predicates.pop_if(|(ptr, _)| std::ptr::eq(*ptr, expr)) {
            self.local.pop();
            self.local.extend(scope);
        }
    }

    pub(in crate::statements::keyed_lookups) fn enter_factor(&mut self, factor: &TableFactor) {
        self.enter_catalog_factor(factor, None);
    }

    pub(in crate::statements::keyed_lookups) fn enter_catalog_factor(
        &mut self,
        factor: &TableFactor,
        ctes: Option<&dyn CteResolver>,
    ) {
        enter_factor(self, factor, ctes);
    }

    pub(in crate::statements::keyed_lookups) fn leave_factor(&mut self, factor: &TableFactor) {
        leave_factor(self, factor);
    }

    fn select_depth(&self) -> usize {
        self.queries
            .last()
            .map_or_else(|| self.local.len().saturating_sub(1), |query| query.depth)
    }
}

fn enter_factor(owners: &mut WildcardOwners, factor: &TableFactor, ctes: Option<&dyn CteResolver>) {
    let pointer = std::ptr::from_ref(factor);
    if matches!(factor, TableFactor::Derived { lateral: false, .. }) {
        let depth = owners.select_depth();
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
    let Some(inputs) = scope.prefixes.remove(&pointer) else {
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
        inputs,
        ..LocalScope::default()
    });
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias: Some(_),
    } = factor
    {
        owners.enter_chains(std::slice::from_ref(table_with_joins), ctes);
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

pub(super) struct QueryScope {
    pub(super) query: *const Query,
    pub(super) wrapped_body: Option<*const Query>,
    pub(super) direct_select: Option<*const Select>,
    pub(super) retained: bool,
    pub(super) depth: usize,
}

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn current_query(&self) -> Option<*const Query> {
        self.queries.last().map(|scope| scope.query)
    }

    pub(in crate::statements::keyed_lookups) fn enter_query(&mut self, query: &Query) {
        self.queries.push(QueryScope {
            query: std::ptr::from_ref(query),
            wrapped_body: match query.body.as_ref() {
                sqlparser::ast::SetExpr::Query(child) => Some(std::ptr::from_ref(child.as_ref())),
                _ => None,
            },
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            retained: false,
            depth: self.local.len(),
        });
    }

    pub(in crate::statements::keyed_lookups) fn leave_query(&mut self) {
        if let Some(scope) = self.queries.pop().filter(|scope| scope.retained) {
            if let Some(parent) = self
                .queries
                .last_mut()
                .filter(|parent| parent.wrapped_body == Some(scope.query))
            {
                parent.retained = true;
            } else {
                self.leave_scope();
            }
        }
    }
}
