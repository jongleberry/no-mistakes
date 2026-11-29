use super::{ident_key, relation_part_key, Audit};
use sqlparser::ast::TableFactor;

pub(super) struct ActiveJoin {
    factor: *const TableFactor,
    alias: String,
}

impl Audit {
    pub(super) fn enter_join(&mut self, factor: &TableFactor) {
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
