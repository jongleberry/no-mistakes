use super::{
    input::Operand, lateral::RowDependencies, null_extension::NullableJoinOutput,
    using::UsingSources, Bindings, FxHashSet, PhysicalInput,
};
use crate::idents::{ident_key, relation_part_key};
use crate::statement_facts::SqlViewValuesWidth;
use sqlparser::ast::{TableAlias, TableFactor, TableWithJoins};
use std::sync::Arc;

mod columns;

#[derive(Clone)]
pub(in super::super) struct JoinOutput {
    pub(in super::super) physical_inputs: Vec<PhysicalInput>,
    pub(in super::super) opaque_input: bool,
    pub(in super::super) candidates: Vec<usize>,
    pub(in super::super) known_columns: FxHashSet<String>,
    pub(in super::super) merged_using: Arc<UsingSources>,
    pub(in super::super) explicit_aliases: FxHashSet<String>,
    pub(in super::super) renamed: bool,
    pub(in super::super) values_width: SqlViewValuesWidth,
    pub(super) nullable: Option<NullableJoinOutput>,
}

impl<'a> Bindings<'a> {
    pub(super) fn register_nested(
        &mut self,
        factor: &'a TableFactor,
        join: &'a TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
        match_columns: &[String],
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
            let renames_columns = !alias.columns.is_empty();
            let ordered_columns = (renames_columns || inner.merged_column_layout)
                .then(|| columns::joined_columns(join))
                .flatten();
            let values_width = ordered_columns.as_ref().map_or_else(
                || inner.values_width(),
                |columns| SqlViewValuesWidth {
                    known: columns.len(),
                    ..Default::default()
                },
            );
            let dependencies = columns::joined_dependencies(&inner, renames_columns, dependencies);
            let qualifier = relation_part_key(&ident_key(&alias.name));
            let nullable = NullableJoinOutput::from_scope(
                &inner,
                alias,
                ordered_columns.as_deref(),
                &values_width,
            );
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
                ordered_columns
                    .and_then(|columns| columns::rename_columns(columns, Some(alias)))
                    .into_iter()
                    .flatten()
                    .collect()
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
            let explicit_aliases = columns::join_aliases(alias, renames_columns, &inner);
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
                    explicit_aliases,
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
            let null_matches = match_columns
                .iter()
                .filter_map(|column| {
                    let matches: RowDependencies = self
                        .scope
                        .null_match_dependencies(&qualifier, Some(column))
                        .cloned()
                        .collect();
                    (!matches.is_empty()).then(|| (column.clone(), matches))
                })
                .collect();
            self.scope.bindings.insert(qualifier, None);
            Operand {
                merged_using,
                dependencies,
                merged_value_dependencies,
                null_matches,
            }
        } else {
            let mut outer = std::mem::take(&mut self.scope);
            let previous_roots = std::mem::take(&mut self.finished_roots);
            self.finished_roots = previous_roots.snapshot();
            self.finished_roots.merge(outer.snapshot());
            let dependencies = self.join_chain(join, candidate);
            let mut inner = std::mem::take(&mut self.scope);
            let dependencies = columns::joined_dependencies(&inner, false, dependencies);
            let merged_using = std::mem::take(&mut inner.merged_using);
            let merged_value_dependencies = std::mem::take(&mut inner.merged_value_dependencies);
            let null_matches = match_columns
                .iter()
                .filter_map(|column| {
                    let matches = inner.unqualified_null_matches(column);
                    (!matches.is_empty()).then(|| (column.clone(), matches))
                })
                .collect();
            outer.merge(inner);
            self.scope = outer;
            self.finished_roots = previous_roots;
            Operand {
                merged_using,
                dependencies,
                merged_value_dependencies,
                null_matches,
            }
        }
    }
}
