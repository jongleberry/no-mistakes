use super::{ident_key, relation_part_key, Bindings, FxHashSet, PhysicalInput};
use sqlparser::ast::{TableAlias, TableFactor, TableWithJoins};

#[derive(Clone)]
pub(in super::super) struct JoinOutput {
    pub(in super::super) physical_inputs: Vec<PhysicalInput>,
    pub(in super::super) opaque_input: bool,
    pub(in super::super) candidates: Vec<usize>,
    pub(in super::super) known_columns: FxHashSet<String>,
    pub(in super::super) renamed: bool,
}

impl<'a> Bindings<'a> {
    pub(super) fn register_nested(
        &mut self,
        factor: &'a TableFactor,
        join: &'a TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
    ) {
        if let Some(alias) = alias {
            let outer = std::mem::take(&mut self.scope);
            let finished_roots = std::mem::take(&mut self.finished_roots);
            self.join_chain(join, candidate);
            self.finished_roots = finished_roots;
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
            let physical_inputs = inner
                .physical_inputs
                .iter()
                .chain(
                    inner
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.physical_inputs),
                )
                .cloned()
                .collect();
            let opaque_input = renamed
                || inner.inputs
                    > inner.known_inputs + inner.physical_inputs.len() + inner.join_outputs.len()
                || inner
                    .join_outputs
                    .values()
                    .any(|output| output.opaque_input);
            if let Some(through) = inner.lateral_outputs.values().copied().max() {
                self.scope
                    .lateral_outputs
                    .insert(qualifier.clone(), through);
            }
            self.scope.join_outputs.insert(
                qualifier.clone(),
                JoinOutput {
                    candidates,
                    physical_inputs,
                    opaque_input,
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
            let mut outer = std::mem::take(&mut self.scope);
            let previous_roots = std::mem::take(&mut self.finished_roots);
            self.finished_roots = previous_roots.snapshot();
            self.finished_roots.merge(outer.snapshot());
            self.join_chain(join, candidate);
            outer.merge(std::mem::take(&mut self.scope));
            self.scope = outer;
            self.finished_roots = previous_roots;
        }
    }
}
