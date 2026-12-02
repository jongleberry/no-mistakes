use super::{
    input::Operand,
    lateral::{LateralDependencies, RowDependencies},
    null_extension::NullableJoinOutput,
    using::UsingSources,
    Bindings, FxHashSet, PhysicalInput,
};
use crate::idents::{ident_key, relation_part_key};
use crate::statement_facts::SqlViewValuesWidth;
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
    pub(in super::super) values_width: SqlViewValuesWidth,
    pub(super) nullable: Option<NullableJoinOutput>,
}

impl JoinOutput {
    pub(super) fn column_candidates(
        &self,
        column: Option<&str>,
    ) -> impl Iterator<Item = usize> + '_ {
        let merged = column.and_then(|column| self.merged_using.get(column));
        let may_read_input = merged.is_none_or(|sources| super::catalog_only(sources))
            && column.is_none_or(|column| !self.known_columns.contains(column));
        let inputs = self.candidates.as_slice();
        merged
            .into_iter()
            .flatten()
            .map(|source| source.index)
            .chain(
                may_read_input
                    .then_some(inputs)
                    .into_iter()
                    .flatten()
                    .copied(),
            )
    }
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
            let dependencies = self.join_chain(join, candidate);
            self.finished_roots = finished_roots;
            outer
                .preceding
                .insert(ptr, self.lateral_ancestors.pop().unwrap());
            let inner = std::mem::replace(&mut self.scope, outer);
            let values_width = inner.values_width();
            let renames_columns = !alias.columns.is_empty();
            let dependencies = joined_dependencies(&inner, renames_columns, dependencies);
            let qualifier = relation_part_key(&ident_key(&alias.name));
            let nullable = NullableJoinOutput::from_scope(&inner, renames_columns, &values_width);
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
            let merged_value_dependencies = if renames_columns {
                Default::default()
            } else {
                inner.merged_value_dependencies.clone()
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
                    values_width,
                    nullable,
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
                merged_value_dependencies,
            }
        } else {
            let mut outer = std::mem::take(&mut self.scope);
            let previous_roots = std::mem::take(&mut self.finished_roots);
            self.finished_roots = previous_roots.snapshot();
            self.finished_roots.merge(outer.snapshot());
            let dependencies = self.join_chain(join, candidate);
            let mut inner = std::mem::take(&mut self.scope);
            let dependencies = joined_dependencies(&inner, false, dependencies);
            let merged_using = std::mem::take(&mut inner.merged_using);
            let merged_value_dependencies = std::mem::take(&mut inner.merged_value_dependencies);
            outer.merge(inner);
            self.scope = outer;
            self.finished_roots = previous_roots;
            Operand {
                merged_using,
                dependencies,
                merged_value_dependencies,
            }
        }
    }
}

fn joined_dependencies(
    scope: &super::Scope,
    renamed: bool,
    dependencies: RowDependencies,
) -> Option<Arc<LateralDependencies>> {
    (!dependencies.is_empty()).then(|| {
        let cross_join = !renamed
            && !scope.row_selecting_join
            && scope
                .join_outputs
                .values()
                .all(|output| !output.opaque_input);
        Arc::new(if cross_join {
            LateralDependencies::cross_join(scope, dependencies)
        } else {
            LateralDependencies::whole(dependencies)
        })
    })
}
