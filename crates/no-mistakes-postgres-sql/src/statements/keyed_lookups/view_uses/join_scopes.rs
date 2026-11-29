use super::{ident_key, relation_part_key, Audit, Scope};
use sqlparser::ast::TableFactor;

pub(super) struct ActiveJoin {
    factor: *const TableFactor,
    alias: String,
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
        let TableFactor::NestedJoin {
            alias: Some(alias), ..
        } = factor
        else {
            return;
        };
        let Some(parent) = self.selects.last_mut() else {
            return;
        };
        let factor = std::ptr::from_ref(factor);
        let Some(inner) = parent.nested_joins.remove(&factor) else {
            return;
        };
        let alias = relation_part_key(&ident_key(&alias.name));
        parent.bindings.remove(&alias);
        parent.inputs -= 1;
        self.active_joins.push(ActiveJoin { factor, alias });
        self.selects.push(inner);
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
            self.finish_select();
            if let Some(parent) = self.selects.last_mut() {
                parent.bindings.insert(active.alias, None);
                parent.inputs += 1;
            }
        }
    }
}
