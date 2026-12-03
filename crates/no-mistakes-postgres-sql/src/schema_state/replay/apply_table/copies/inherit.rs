use super::RelationKey;
use crate::schema_state::events::SqlSchemaCreateTable;
use crate::schema_state::model::SchemaCoverageCategory as Cat;
use crate::schema_state::objects::{SchemaColumn, SchemaRelation};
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
        let categories: &[Cat] = if partition {
            &[
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Partitions,
                Cat::Triggers,
            ]
        } else {
            &[Cat::Columns, Cat::Constraints, Cat::Partitions]
        };
        for &category in categories {
            if parent.is_none_or(|parent| !parent.coverage.category(category).is_proven()) {
                destination.coverage.mark_unknown(
                    category,
                    "parent schema is missing or has unknown coverage",
                    &destination.provenance,
                );
            }
        }
        let Some(parent) = parent else {
            return;
        };
        if parent.coverage.columns.is_proven() {
            for column in &parent.columns {
                self.inherit_column(destination, column, partition);
            }
        }
        if parent.coverage.constraints.is_proven() {
            inherit_checks(destination, parent);
        }
    }

    fn inherit_column(
        &mut self,
        destination: &mut SchemaRelation,
        column: &SchemaColumn,
        partition: bool,
    ) {
        if let Some(&position) = self.columns.get(&column.name) {
            let existing = &mut destination.columns[position];
            existing.inheritance_count += 1;
            existing.nullable &= column.nullable || column.not_null_no_inherit;
            if existing.default_expression.is_none() {
                existing.default_ast.clone_from(&column.default_ast);
                existing
                    .default_sequence
                    .clone_from(&column.default_sequence);
                existing
                    .default_expression
                    .clone_from(&column.default_expression);
            } else if column.default_expression.is_some()
                && existing.default_expression != column.default_expression
            {
                self.conflicting_defaults.insert(column.name.clone());
            }
            if existing.data_type != column.data_type
                || existing.generated != column.generated
                || existing.generated_expression != column.generated_expression
            {
                mark_ambiguous_column(destination);
            }
        } else {
            let mut column = column.clone();
            self.columns
                .insert(column.name.clone(), destination.columns.len());
            column.provenance = destination.provenance.clone();
            column.local = false;
            column.local_not_null = false;
            column.nullable |= column.not_null_no_inherit;
            column.not_null_no_inherit = false;
            column.inheritance_count = 1;
            column.identity = column.identity.filter(|_| partition);
            column.comment = None;
            column.comment_provenance = None;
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
        existing.local = !partition;
        existing.local_not_null |= column.local_not_null;
        existing.provenance = column.provenance;
        existing.nullable &= column.nullable;
        if column.default_expression.is_some() {
            self.conflicting_defaults.remove(&column.name);
            existing.default_expression = column.default_expression;
            existing.default_ast = column.default_ast;
            existing.default_sequence = column.default_sequence;
        }
        if column.generated.is_some() {
            existing.generated = column.generated;
            existing.generated_expression = column.generated_expression;
            existing.generated_ast = column.generated_ast;
        }
        if column.identity.is_some() {
            existing.identity = column.identity;
        }
        if column.comment.is_some() {
            existing.comment = column.comment;
            existing.comment_provenance = column.comment_provenance;
        }
        if !partition && existing.data_type != column.data_type {
            mark_ambiguous_column(destination);
        }
    }

    pub(super) fn finish(self, destination: &mut SchemaRelation) {
        if !self.conflicting_defaults.is_empty() {
            mark_ambiguous_column(destination);
        }
    }
}

fn inherit_checks(destination: &mut SchemaRelation, parent: &SchemaRelation) {
    for (name, check) in &parent.check_constraints {
        if check.no_inherit {
            continue;
        }
        if let Some(existing) = destination.check_constraints.get_mut(name) {
            existing.inheritance_count += 1;
            existing.validated &= check.validated;
            if existing.definition != check.definition {
                destination.coverage.mark_unknown(
                    Cat::Constraints,
                    "inherited CHECK definitions conflict",
                    &destination.provenance,
                );
            }
        } else {
            let mut check = check.clone();
            check.local = false;
            check.inheritance_count = 1;
            check.provenance = destination.provenance.clone();
            destination.check_constraints.insert(name.clone(), check);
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
