use super::super::model::{
    CatalogCheck, CatalogForeignKey, CatalogIndexInfo, CatalogIndexKey, CatalogTrigger,
    CatalogUnique,
};
use super::super::partition::{parse_partition_key, PartitionParseError};
use super::super::snapshot::{SnapshotIndex, SnapshotTable};
use super::super::trigger::parse_trigger;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

pub(super) fn foreign_keys(table: &SnapshotTable) -> Vec<CatalogForeignKey> {
    table
        .foreign_keys
        .iter()
        .map(|(name, key)| CatalogForeignKey {
            name: name.clone(),
            columns: key.columns.clone(),
            referenced_table: key.referenced_table.clone(),
            referenced_columns: key.referenced_columns.clone(),
            on_delete: key.on_delete.to_ascii_lowercase(),
            on_update: key.on_update.to_ascii_lowercase(),
            validated: key.validated,
            deferrable: key.deferrable,
        })
        .collect()
}

pub(super) fn checks(table: &SnapshotTable) -> Vec<CatalogCheck> {
    table
        .check_constraints
        .iter()
        .map(|(name, check)| CatalogCheck {
            name: name.clone(),
            definition: check.definition.clone(),
            validated: check.validated,
        })
        .collect()
}

pub(super) fn uniques(table: &SnapshotTable) -> Vec<CatalogUnique> {
    table
        .unique_constraints
        .iter()
        .map(|(name, constraint)| CatalogUnique {
            name: name.clone(),
            columns: constraint.columns.clone(),
            definition: constraint.definition.clone(),
        })
        .collect()
}

pub(super) fn indexes(
    indexes: &BTreeMap<String, SnapshotIndex>,
    columns: Option<&BTreeMap<String, super::super::snapshot::SnapshotColumn>>,
) -> Vec<CatalogIndexInfo> {
    indexes
        .iter()
        .map(|(name, index)| index_info(name, index, columns))
        .collect()
}

fn index_info(
    name: &str,
    index: &SnapshotIndex,
    columns: Option<&BTreeMap<String, super::super::snapshot::SnapshotColumn>>,
) -> CatalogIndexInfo {
    CatalogIndexInfo {
        state_unobserved: index.state_unobserved,
        migration_lookup_proof: index.migration_lookup_proof,
        static_uniqueness: index.static_uniqueness,
        immediate: index.immediate.unwrap_or(true),
        valid: index.valid,
        ready: index.ready,
        live: index.live.unwrap_or(true),
        name: name.to_string(),
        unique: index.unique,
        primary: index.primary,
        constraint_backed: index.constraint_backed,
        attached_partition: index.attached_partition,
        access_method: index.access_method.clone(),
        keys: index
            .keys
            .iter()
            .map(|key| CatalogIndexKey {
                lookup_collation: match key.collation.as_deref() {
                    None => Some(true),
                    Some(collation) => {
                        let column = key
                            .column
                            .as_ref()
                            .and_then(|c| columns?.get(c))
                            .and_then(|c| c.collation.as_deref());
                        match column {
                            Some(c) if c == collation => Some(true),
                            Some(c) => same_collation(c, collation),
                            _ if key.ordering_supported == Some(true) => Some(true),
                            None if collation == "pg_catalog.\"default\"" => Some(true),
                            _ => None,
                        }
                    }
                },
                lookup_ordering: index.access_method == "btree"
                    && key
                        .ordering_supported
                        .unwrap_or(key.opclass.is_none() && key.collation.is_none()),
                ordering_supported: index.access_method.eq_ignore_ascii_case("btree")
                    && key.ordering_supported.unwrap_or(true),
                collation: key.collation.clone(),
                opclass: key.opclass.clone(),
                column: key.column.clone(),
                expression: key.expression.clone(),
                expression_ast: key.expression_ast.clone().or_else(|| {
                    if key.column.is_some() {
                        return None;
                    }
                    no_mistakes_postgres_sql::parse_postgres_expression(&key.expression)
                        .map(Box::new)
                }),
            })
            .collect(),
        predicate: index.predicate.clone(),
        predicate_terms: index.predicate_ast.as_deref().map(super::predicate_terms),
        definition: index.definition.clone(),
    }
}

pub(super) fn triggers(
    path: &str,
    table: &str,
    snapshot: &SnapshotTable,
    identities: &mut BTreeMap<String, String>,
) -> Result<Vec<CatalogTrigger>> {
    snapshot
        .triggers
        .iter()
        .map(|(name, trigger)| {
            let parsed = trigger
                .parsed
                .clone()
                .map(Ok)
                .unwrap_or_else(|| parse_trigger(&trigger.definition))
                .map_err(|_| {
                anyhow::anyhow!(
                    "schemaCatalogPath {path}: table {table} trigger {name} has an unreadable definition"
                )
            })?;
            identities.insert(name.clone(), parsed.function_identity);
            Ok(CatalogTrigger {
                name: name.clone(),
                timing: parsed.timing,
                events: parsed.events,
                update_columns: parsed.update_columns,
                for_each_row: parsed.for_each_row,
                function: parsed.function,
                arguments: parsed.arguments,
                when: parsed.when,
                definition: trigger.definition.clone(),
            })
        })
        .collect()
}

pub(super) fn partition_key(
    path: &str,
    table: &str,
    snapshot: &SnapshotTable,
) -> Result<Option<super::super::model::PartitionKey>> {
    let Some(partition) = &snapshot.physical_partition else {
        return Ok(None);
    };
    match parse_partition_key(&partition.key) {
        Ok(mut key) => {
            key.default_only = partition.default_only;
            key.default_leaf_only = partition.default_leaf_only();
            Ok(Some(key))
        }
        Err(PartitionParseError::Strategy(strategy)) => bail!(
            "schemaCatalogPath {path}: table {table} has unsupported partition strategy {strategy}"
        ),
        Err(PartitionParseError::Syntax) => {
            bail!("schemaCatalogPath {path}: table {table} has unreadable partition key")
        }
    }
}

// Distinct names cannot denote the same collation. A missing schema
// qualifier leaves the owner uncertain when the bare names match.
fn same_collation(left: &str, right: &str) -> Option<bool> {
    use super::super::names::split_name;
    let (a, x) = split_name(left);
    let (b, y) = split_name(right);
    if x != y {
        return Some(false);
    }
    Some(a? == b?)
}
