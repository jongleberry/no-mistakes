use super::{
    input::Operand, lateral::LateralDependencies, using::UsingSources, Bindings, FxHashSet,
    PhysicalInput,
};
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::{TableAlias, TableFactor, TableWithJoins};
use std::sync::Arc;

#[derive(Clone)]
pub(in super::super) struct JoinOutput {
    pub(in super::super) physical_inputs: Vec<PhysicalInput>,
    pub(in super::super) opaque_input: bool,
    pub(in super::super) candidates: Vec<usize>,
    pub(in super::super) known_columns: FxHashSet<String>,
    pub(in super::super) merged_using: Arc<UsingSources>,
    pub(in super::super) renamed: bool,
}

impl<'a> Bindings<'a> {
    pub(super) fn register_nested(
        &mut self,
        factor: &'a TableFactor,
        join: &'a TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
    ) -> Operand {
        if let Some(alias) = alias {
            let mut outer = std::mem::take(&mut self.scope);
            let ptr = std::ptr::from_ref(factor);
            let prefix = outer
                .preceding
                .remove(&ptr)
                .expect("aliased joins have a preceding scope");
            self.lateral_ancestors.push(prefix);
            let finished_roots = std::mem::take(&mut self.finished_roots);
            let dependencies = joined_dependencies(self.join_chain(join, candidate));
            self.finished_roots = finished_roots;
            outer
                .preceding
                .insert(ptr, self.lateral_ancestors.pop().unwrap());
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
            let renames_columns = !alias.columns.is_empty();
            let known_columns = if renames_columns {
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
            let renamed =
                renames_columns || inner.join_outputs.values().any(|output| output.renamed);
            let merged_using = if renames_columns {
                Default::default()
            } else {
                inner.merged_using.clone()
            };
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
            if let Some(dependencies) = &dependencies {
                self.scope
                    .lateral_outputs
                    .insert(qualifier.clone(), Arc::clone(dependencies));
            }
            self.scope.join_outputs.insert(
                qualifier.clone(),
                JoinOutput {
                    candidates,
                    physical_inputs,
                    opaque_input,
                    known_columns,
                    merged_using: Arc::new(merged_using.clone()),
                    renamed,
                },
            );
            self.scope
                .nested_joins
                .insert(std::ptr::from_ref(factor), inner);
            self.scope.inputs += 1;
            self.scope.bindings.insert(qualifier, None);
            Operand {
                merged_using,
                dependencies,
            }
        } else {
            let mut outer = std::mem::take(&mut self.scope);
            let previous_roots = std::mem::take(&mut self.finished_roots);
            self.finished_roots = previous_roots.snapshot();
            self.finished_roots.merge(outer.snapshot());
            let dependencies = joined_dependencies(self.join_chain(join, candidate));
            let mut inner = std::mem::take(&mut self.scope);
            let merged_using = std::mem::take(&mut inner.merged_using);
            outer.merge(inner);
            self.scope = outer;
            self.finished_roots = previous_roots;
            Operand {
                merged_using,
                dependencies,
            }
        }
    }
}

fn joined_dependencies(dependencies: FxHashSet<usize>) -> Option<Arc<LateralDependencies>> {
    (!dependencies.is_empty()).then(|| Arc::new(LateralDependencies::whole(dependencies)))
}
