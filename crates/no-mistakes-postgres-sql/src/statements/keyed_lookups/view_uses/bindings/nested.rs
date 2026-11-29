use super::{ident_key, relation_part_key, Bindings};
use sqlparser::ast::{TableAlias, TableWithJoins};

impl Bindings<'_> {
    pub(super) fn register_nested(
        &mut self,
        join: &TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
    ) {
        if let Some(alias) = alias {
            let outer = std::mem::take(&mut self.scope);
            self.join_chain(join, candidate, false, None);
            self.scope = outer;
            self.scope.inputs += 1;
            self.scope
                .bindings
                .insert(relation_part_key(&ident_key(&alias.name)), None);
        } else {
            self.join_chain(join, candidate, false, None);
        }
    }
}
