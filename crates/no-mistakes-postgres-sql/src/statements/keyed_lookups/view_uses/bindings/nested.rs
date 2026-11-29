use super::{ident_key, relation_part_key, Bindings};
use sqlparser::ast::{TableAlias, TableFactor, TableWithJoins};

impl Bindings<'_> {
    pub(super) fn register_nested(
        &mut self,
        factor: &TableFactor,
        join: &TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
    ) {
        if let Some(alias) = alias {
            let outer = std::mem::take(&mut self.scope);
            self.join_chain(join, candidate, false, None);
            let inner = std::mem::replace(&mut self.scope, outer);
            self.scope
                .nested_joins
                .insert(std::ptr::from_ref(factor), inner);
            self.scope.inputs += 1;
            self.scope
                .bindings
                .insert(relation_part_key(&ident_key(&alias.name)), None);
        } else {
            self.join_chain(join, candidate, false, None);
        }
    }
}
