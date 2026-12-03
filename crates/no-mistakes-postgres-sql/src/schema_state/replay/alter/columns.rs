use super::{expressions, RelationKey};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaIndex, SchemaProvenance, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn drop(
    state: &mut SchemaState,
    root: RelationKey,
    columns: &[String],
    only: bool,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    for column in columns {
        drop_column(state, &root, column, only, if_exists, cascade, provenance);
    }
}

pub(super) fn drop_column(
    state: &mut SchemaState,
    root: &RelationKey,
    column: &str,
    only: bool,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let mut dropped = BTreeMap::new();
    let targets = super::mutation_targets(state, root.clone(), false);
    for key in targets {
        let relation = state
            .relations
            .get_mut(&key)
            .expect("existing mutation target");
        let parents = relation
            .inherited_from
            .iter()
            .chain(relation.partition_of.iter());
        let removed_parents = parents.filter(|p| dropped.contains_key(*p)).count();
        let Some(index) = relation.columns.iter().position(|col| col.name == column) else {
            if !if_exists && !relation.coverage.columns.is_proven() {
                relation.coverage.mark_unknown(
                    Cat::Indexes,
                    "DROP COLUMN target is unproven",
                    provenance,
                );
                relation.coverage.mark_unknown(
                    Cat::Constraints,
                    "DROP COLUMN target is unproven",
                    provenance,
                );
            }
            continue;
        };
        let col = &mut relation.columns[index];
        if key != *root {
            if removed_parents == 0 {
                continue;
            }
            col.inheritance_count = col.inheritance_count.saturating_sub(removed_parents);
            if only {
                col.local = true;
            }
            if col.local || col.inheritance_count > 0 {
                continue;
            }
        }
        let mut removed = BTreeSet::from([column.to_string()]);
        if cascade {
            for col in &relation.columns {
                if col
                    .generated_ast
                    .as_ref()
                    .is_some_and(|ast| expressions::references(ast, column))
                {
                    removed.insert(col.name.clone());
                }
            }
        }
        relation.columns.retain(|col| !removed.contains(&col.name));
        if relation
            .primary_key
            .as_ref()
            .is_some_and(|pk| intersects(&pk.columns, &removed))
        {
            relation.primary_key = None;
        }
        relation
            .unique_constraints
            .retain(|_, constraint| !intersects(&constraint.columns, &removed));
        relation
            .foreign_keys
            .retain(|_, fk| !intersects(&fk.columns, &removed));
        relation
            .indexes
            .retain(|_, index| !index_references(index, &removed));
        relation
            .unique_constraints
            .retain(|name, _| relation.indexes.contains_key(name));
        if relation
            .primary_key
            .as_ref()
            .is_some_and(|pk| !relation.indexes.contains_key(&pk.name))
        {
            relation.primary_key = None;
        }
        relation.check_constraints.retain(|_, check| {
            !check.expression.as_ref().is_some_and(|ast| {
                removed
                    .iter()
                    .any(|column| expressions::references(ast, column))
            })
        });
        dropped.insert(key, removed);
    }
    remove_column_dependents(state, &dropped, cascade, provenance);
}

fn remove_column_dependents(
    state: &mut SchemaState,
    dropped: &BTreeMap<RelationKey, BTreeSet<String>>,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let sequence_count = state.sequences.len();
    state.sequences.retain(|_, sequence| {
        sequence
            .owned_by
            .as_ref()
            .is_none_or(|(schema, table, column)| {
                !dropped
                    .get(&(schema.clone(), table.clone()))
                    .is_some_and(|removed| removed.contains(column))
            })
    });
    if !cascade {
        return;
    }
    super::super::auxiliary::drop_column_dependents(state, dropped, provenance);
    for relation in state.relations.values_mut() {
        relation.foreign_keys.retain(|_, fk| {
            !dropped
                .get(&(fk.referenced_schema.clone(), fk.referenced_table.clone()))
                .is_some_and(|removed| intersects(&fk.referenced_columns, removed))
        });
        if sequence_count != state.sequences.len()
            && relation
                .columns
                .iter()
                .any(|col| col.default_expression.is_some())
        {
            relation.coverage.mark_unknown(
                Cat::Columns,
                "DROP COLUMN CASCADE may remove defaults referencing owned sequences",
                provenance,
            );
        }
    }
}

fn intersects(columns: &[String], removed: &BTreeSet<String>) -> bool {
    columns.iter().any(|column| removed.contains(column))
}

fn index_references(index: &SchemaIndex, removed: &BTreeSet<String>) -> bool {
    intersects(&index.include_columns, removed)
        || index.keys.iter().any(|key| {
            key.column
                .as_ref()
                .is_some_and(|column| removed.contains(column))
        })
        || index.ast.as_ref().is_some_and(|ast| {
            removed.iter().any(|column| {
                ast.columns
                    .iter()
                    .any(|key| expressions::references(&key.column.expr, column))
                    || ast
                        .predicate
                        .as_ref()
                        .is_some_and(|expr| expressions::references(expr, column))
            })
        })
}

mod rename;
pub(super) use rename::rename;
