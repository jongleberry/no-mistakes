use super::RelationKey;
use crate::schema_state::events::SqlSchemaCreateTable;
use crate::schema_state::model::SchemaCoverageCategory as Cat;
use crate::schema_state::objects::{SchemaColumn, SchemaRelation};
use crate::schema_state::replay::apply_constraints::checks;
use crate::schema_state::SchemaState;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
pub(super) struct Inherited {
    columns: BTreeMap<String, usize>,
    conflicting_defaults: BTreeSet<String>,
}

pub(super) fn populate(
    state: &SchemaState,
    create: &SqlSchemaCreateTable,
    destination: &mut SchemaRelation,
) -> Inherited {
    let mut inherited = Inherited::default();
    if create.partition_of.is_some() {
        let parent = destination.partition_of.clone();
        inherited.copy_parent(state, destination, parent.as_ref(), true);
    } else {
        let parents = destination.inherited_from.clone();
        for parent in &parents {
            inherited.copy_parent(state, destination, Some(parent), false);
        }
        if parents.len() != create.inherits.len() {
            inherited.copy_parent(state, destination, None, false);
        }
    }
    inherited
}

impl Inherited {
    fn copy_parent(
        &mut self,
        state: &SchemaState,
        destination: &mut SchemaRelation,
        key: Option<&RelationKey>,
        partition: bool,
    ) {
        let parent = key.and_then(|key| state.relations.get(key));
        let reason = "parent schema is missing or has unknown coverage";
        let categories = [Cat::Constraints, Cat::Partitions];
        let extra = partition.then_some([Cat::Indexes, Cat::Triggers]);
        // Partition index copying propagates primary-only uncertainty separately.
        let checks_known = parent.is_some_and(|parent| {
            parent.coverage.constraints.is_proven()
                || (partition && parent.coverage.non_primary_constraints_proven())
        });
        let at = destination.provenance.clone();
        let coverage = parent.map(|parent| &parent.coverage);
        destination.coverage.copy_columns_gap(coverage, reason, &at);
        for category in categories.into_iter().chain(extra.into_iter().flatten()) {
            let known = match category {
                Cat::Constraints => checks_known,
                _ => coverage.is_some_and(|coverage| coverage.category(category).is_proven()),
            };
            if !known {
                destination.mark_unknown(category, reason, &at);
            }
        }
        let Some(parent) = parent else {
            return;
        };
        if parent.coverage.generated_columns_gap().is_none() {
            for column in &parent.columns {
                let column = column.copied(&parent.coverage);
                self.inherit_column(destination, column, partition);
            }
        }
        if checks_known {
            checks::inherit(destination, parent);
        }
    }

    fn inherit_column(
        &mut self,
        destination: &mut SchemaRelation,
        mut column: SchemaColumn,
        partition: bool,
    ) {
        if let Some(&position) = self.columns.get(&column.name) {
            let existing = &mut destination.columns[position];
            existing.inheritance_count += 1;
            if existing.nullable && !column.nullable && !column.not_null_no_inherit {
                existing.nullable = false;
                existing.not_null_name.clone_from(&column.not_null_name);
            }
            if existing.default_expression.is_none() {
                existing.default_ast.clone_from(&column.default_ast);
                existing
                    .default_domain_casts
                    .clone_from(&column.default_domain_casts);
                existing
                    .default_provenance
                    .clone_from(&column.default_provenance);
                existing.default_sequence = column.default_sequence.clone();
                existing
                    .default_expression
                    .clone_from(&column.default_expression);
            } else if column.default_expression.is_some()
                && existing.default_expression != column.default_expression
            {
                self.conflicting_defaults.insert(column.name.clone());
            } else if column.default_expression.is_some()
                && column.default_provenance != existing.default_provenance
            {
                existing.default_provenance = None;
            }
            if existing.generated_provenance != column.generated_provenance {
                existing.generated_provenance = None;
            }
            if !existing.same_replay_type(&column)
                || existing.generated != column.generated
                || existing.generated_expression != column.generated_expression
            {
                mark_ambiguous_column(destination);
            }
        } else {
            self.columns
                .insert(column.name.clone(), destination.columns.len());
            column.bind_copy(&destination.provenance);
            column.local = false;
            column.local_not_null = false;
            if column.not_null_no_inherit {
                column.nullable = true;
                column.not_null_name = None;
                column.not_null_no_inherit = false;
            }
            column.inheritance_count = 1;
            column.identity = column.identity.filter(|_| partition);
            column.comment = None;
            column.comment_uncertain = None;
            column.comment_provenance = None;
            column.comment_removed_at = None;
            destination.columns.push(column);
        }
    }

    pub(super) fn add_column(&mut self, destination: &mut SchemaRelation, column: SchemaColumn) {
        let partition = destination.partition_of.is_some();
        let Some(&position) = self.columns.get(&column.name) else {
            destination.columns.push(column);
            return;
        };
        let existing = &mut destination.columns[position];
        let conflicting_type = !partition && !existing.merge_local_type(&column);
        existing.local = !partition;
        existing.local_not_null |= column.local_not_null;
        existing.provenance = column.provenance;
        if !column.nullable {
            existing.nullable = false;
            existing.not_null_name = column.not_null_name;
        }
        if column.default_expression.is_some() {
            self.conflicting_defaults.remove(&column.name);
            existing.default_expression = column.default_expression;
            existing.default_ast = column.default_ast;
            existing.default_domain_casts = column.default_domain_casts;
            existing.default_provenance = column.default_provenance;
            existing.default_sequence = column.default_sequence;
        }
        if column.generated.is_some() {
            existing.generated = column.generated;
            existing.generated_expression = column.generated_expression;
            existing.generated_ast = column.generated_ast;
            existing.generated_domain_casts = column.generated_domain_casts;
            existing.generated_provenance = column.generated_provenance;
        }
        if column.identity.is_some() {
            existing.identity = column.identity;
        }
        existing.comment_uncertain = column.comment_uncertain;
        if column.comment.is_some() {
            existing.comment = column.comment;
            existing.comment_provenance = column.comment_provenance;
            existing.comment_removed_at = None;
        }
        if conflicting_type {
            mark_ambiguous_column(destination);
        }
    }

    pub(super) fn finish(self, destination: &mut SchemaRelation) {
        if !self.conflicting_defaults.is_empty() {
            mark_ambiguous_column(destination);
        }
    }
}

fn mark_ambiguous_column(destination: &mut SchemaRelation) {
    destination.coverage.mark_unknown(
        Cat::Columns,
        "inherited column definitions conflict",
        &destination.provenance,
    );
}
