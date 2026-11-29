use super::{ident_key, relation_part_key, Bindings, JoinOutput};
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
            let qualifier = relation_part_key(&ident_key(&alias.name));
            let candidates = inner
                .candidates
                .iter()
                .chain(
                    inner
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.candidates),
                )
                .copied()
                .collect();
            let renamed = !alias.columns.is_empty();
            let known_columns = if renamed {
                Default::default()
            } else {
                inner
                    .known_columns
                    .iter()
                    .chain(
                        inner
                            .join_outputs
                            .values()
                            .flat_map(|output| &output.known_columns),
                    )
                    .cloned()
                    .collect()
            };
            let renamed = renamed || inner.join_outputs.values().any(|output| output.renamed);
            self.scope.join_outputs.insert(
                qualifier.clone(),
                JoinOutput {
                    candidates,
                    known_columns,
                    renamed,
                },
            );
            self.scope
                .nested_joins
                .insert(std::ptr::from_ref(factor), inner);
            self.scope.inputs += 1;
            self.scope.bindings.insert(qualifier, None);
        } else {
            self.join_chain(join, candidate, false, None);
        }
    }
}
