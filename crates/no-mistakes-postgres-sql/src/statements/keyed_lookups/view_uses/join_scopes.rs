use super::{Audit, Scope};
use sqlparser::ast::TableFactor;

pub(super) struct ActiveJoin {
    factor: *const TableFactor,
    parent: Scope,
    nested: bool,
}

pub(super) struct HiddenDerivedInputs {
    factor: *const TableFactor,
    scopes: Vec<Scope>,
}

impl Audit {
    pub(super) fn enter_join(&mut self, factor: &TableFactor) {
        if matches!(factor, TableFactor::Derived { lateral: false, .. }) {
            let depth = self.queries.last().map_or_else(
                || self.selects.len().saturating_sub(1),
                |query| query.scope_depth,
            );
            self.hidden_derived_inputs.push(HiddenDerivedInputs {
                factor: std::ptr::from_ref(factor),
                scopes: self.selects.split_off(depth),
            });
            return;
        }
        let Some(parent) = self.selects.last_mut() else {
            return;
        };
        let factor = std::ptr::from_ref(factor);
        let Some(prefix) = parent.preceding.remove(&factor) else {
            return;
        };
        let inner = parent.nested_joins.remove(&factor);
        let previous = std::mem::replace(parent, prefix);
        self.active_joins.push(ActiveJoin {
            factor,
            parent: previous,
            nested: inner.is_some(),
        });
        if let Some(inner) = inner {
            self.selects.push(inner);
        }
    }

    pub(super) fn leave_join(&mut self, factor: &TableFactor) {
        if let Some(hidden) = self
            .hidden_derived_inputs
            .pop_if(|hidden| std::ptr::eq(hidden.factor, factor))
        {
            self.selects.extend(hidden.scopes);
            return;
        }
        if let Some(active) = self
            .active_joins
            .pop_if(|active| std::ptr::eq(active.factor, factor))
        {
            if active.nested {
                self.finish_select();
            }
            self.finish_select();
            self.selects.push(active.parent);
        }
    }
}
