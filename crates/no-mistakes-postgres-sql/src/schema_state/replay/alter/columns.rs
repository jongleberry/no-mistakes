use super::{expressions, RelationKey};
use crate::schema_state::SchemaCoverageCategory as Cat;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use std::collections::{BTreeMap, BTreeSet};
mod indexes;
mod rename;
pub(in crate::schema_state::replay) use indexes::referenced_key_columns;
pub(super) use rename::rename;
pub(super) fn set_type(
    state: &mut SchemaState,
    targets: Vec<RelationKey>,
    name: &str,
    data_type: &str,
    type_name: Option<&SqlQualifiedName>,
    catalog_array: Option<&str>,
    provenance: &SchemaProvenance,
) {
    let binding = super::super::columns::bind_type(state, type_name);
    let domain_type = binding.domain_name(data_type);
    let catalog_text = binding.catalog_text(state, data_type);
    let catalog_array = binding.catalog_array(catalog_array).map(str::to_owned);
    let uncertainty = binding.uncertainty(provenance);
    for target in targets {
        let relation = state.relations.get_mut(&target).expect("ALTER target");
        let columns = &mut relation.columns;
        if let Some(column) = columns.iter_mut().find(|column| column.name == name) {
            column.last_binding_change = Some(Box::new(provenance.clone()));
            data_type.clone_into(&mut column.data_type);
            column.catalog_text = catalog_text;
            column.catalog_array.clone_from(&catalog_array);
            column.enum_type.clone_from(&binding.enum_type);
            column.domain_type.clone_from(&domain_type);
            column.statement_step = state.type_lookup_step;
            column.type_uncertainty.clone_from(&uncertainty);
        }
    }
}

pub(super) fn drop(
    state: &mut SchemaState,
    root: RelationKey,
    columns: &[String],
    only: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    for column in columns {
        drop_column(state, &root, column, only, cascade, provenance);
    }
}

pub(super) fn drop_column(
    state: &mut SchemaState,
    root: &RelationKey,
    column: &str,
    only: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let mut dropped = BTreeMap::new();
    let mut unproven = BTreeSet::new();
    let mut dropped_keys = Vec::new();
    let targets = super::resolve::inheritance_order(state, root);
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
            if !relation.coverage.columns.is_proven() {
                let categories = if only && key != *root {
                    &[Cat::Indexes, Cat::Constraints][..]
                } else {
                    unproven.insert(key);
                    &[Cat::Indexes, Cat::Constraints, Cat::Triggers, Cat::Rls][..]
                };
                for &category in categories {
                    relation.mark_unknown(category, "DROP COLUMN target is unproven", provenance);
                }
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
        let keys = indexes::drop_for_columns(&mut relation.indexes, &removed, cascade);
        dropped_keys.extend(keys.into_iter().map(|columns| (key.clone(), columns)));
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
    remove_column_dependents(state, &dropped, &unproven, column, cascade, provenance);
    for (relation, columns) in dropped_keys {
        super::constraints::drop_referencing_foreign_keys(state, &relation, &columns, provenance);
    }
}

fn remove_column_dependents(
    state: &mut SchemaState,
    dropped: &BTreeMap<RelationKey, BTreeSet<String>>,
    unproven: &BTreeSet<RelationKey>,
    column: &str,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let mut sequences = Vec::new();
    state.retain_replayed_sequences(|name, sequence| {
        let owned_by_dropped_column =
            sequence
                .owned_by
                .as_ref()
                .is_some_and(|(schema, table, owned_column)| {
                    let owner = (schema.clone(), table.clone());
                    dropped
                        .get(&owner)
                        .is_some_and(|removed| removed.contains(owned_column))
                        || (owned_column == column && unproven.contains(&owner))
                });
        if owned_by_dropped_column {
            sequences.push(name.clone());
        }
        !owned_by_dropped_column
    });
    if !cascade {
        return;
    }
    super::super::auxiliary::drop_column_dependents(state, dropped, unproven, provenance);
    if !sequences.is_empty() {
        super::super::dependencies::invalidate_dropped_relation_expressions(
            state, sequences, provenance,
        );
    }
    for relation in state.relations.values_mut() {
        relation.foreign_keys.retain(|_, fk| {
            !dropped
                .get(&(fk.referenced_schema.clone(), fk.referenced_table.clone()))
                .is_some_and(|removed| intersects(&fk.referenced_columns, removed))
        });
    }
}

fn intersects(columns: &[String], removed: &BTreeSet<String>) -> bool {
    columns.iter().any(|column| removed.contains(column))
}
