//! Adapt a static `SchemaState` into today's `SchemaCatalog`.
use super::build;
use super::model::CatalogCoverage;
use super::snapshot::{
    Snapshot, SnapshotCheck, SnapshotForeignKey, SnapshotKeyConstraint, SnapshotPartition,
    SnapshotPrimaryKey, SnapshotTable,
};
use super::SchemaCatalog;
use anyhow::Result;
use no_mistakes_postgres_sql::{SchemaRelation, SchemaRelationKind, SchemaState};
use std::collections::BTreeMap;

mod auxiliary;
pub(super) use auxiliary::function_key;
mod objects;
mod partitions;
mod quote;
pub(in crate::catalog) use auxiliary::format_function_arguments;
use no_mistakes_postgres_sql::idents::pg_quote_ident;
use objects::convert_column;
pub(super) use objects::convert_index;
use partitions::PartitionFacts;
use quote::format_reference;
pub(in crate::catalog) use quote::format_reference as format_scoped_reference;
pub(super) use quote::format_relation_key;

/// Build a `SchemaCatalog` from `SchemaState`, marking coverage `Partial` when any fact is unknown.
pub(super) fn from_schema_state(
    state: &SchemaState,
    schema: Option<&str>,
) -> Result<SchemaCatalog> {
    build::from_snapshot("<static-schema>", snapshot_from_state(state, schema))
}

pub(super) fn snapshot_from_state(state: &SchemaState, schema: Option<&str>) -> Snapshot {
    let partitions = PartitionFacts::from_state(state);
    let mut tables = BTreeMap::new();
    let mut views = BTreeMap::new();
    let (functions, routines_proven) = auxiliary::functions(state, schema);
    let (enums, enums_proven) = auxiliary::enums(state, schema);
    let mut relations_proven = !state.has_relation_opacity();
    for ((rel_schema, rel_name), rel) in &state.relations {
        if rel.temporary
            || rel_schema == "pg_temp"
            || schema.is_some_and(|target| rel_schema != target)
        {
            continue;
        }
        let key = format_relation_key(rel_schema, rel_name, schema);
        if matches!(
            rel.kind,
            SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
        ) {
            relations_proven &= rel.coverage.all_proven();
            tables.insert(key, convert_table(&partitions, rel, schema));
        } else if let Some(view) = auxiliary::view(rel) {
            relations_proven &= !view.definition.is_empty()
                && (!view.materialized || rel.coverage.indexes.is_proven());
            views.insert(key, view);
        } else {
            relations_proven = false;
        }
    }
    Snapshot {
        coverage: if relations_proven
            && state.opaque_statements.is_empty()
            && routines_proven
            && enums_proven
        {
            CatalogCoverage::Complete
        } else {
            CatalogCoverage::Partial
        },
        relation_coverage: Some(if relations_proven {
            CatalogCoverage::Complete
        } else {
            CatalogCoverage::Partial
        }),
        column_allowances_proven: relations_proven && enums_proven,
        schema: schema.map(str::to_owned),
        tables,
        views,
        functions,
        enums,
        ..Default::default()
    }
}

fn convert_table(
    partitions: &PartitionFacts<'_>,
    rel: &SchemaRelation,
    selected_schema: Option<&str>,
) -> SnapshotTable {
    let relation_kind = match rel.kind {
        SchemaRelationKind::PartitionedTable => "partitioned table".to_string(),
        _ => "table".to_string(),
    };
    let columns = rel
        .columns
        .iter()
        .enumerate()
        .filter(|_| rel.coverage.columns.is_proven())
        .map(|(index, col)| {
            (
                col.name.clone(),
                convert_column(col, (index + 1) as u32, selected_schema),
            )
        })
        .collect();
    let primary_key = rel
        .primary_key
        .as_ref()
        .filter(|_| rel.coverage.constraints.is_proven())
        .map(|pk| SnapshotPrimaryKey {
            columns: pk.columns.clone(),
        });
    let foreign_keys = rel
        .foreign_keys
        .values()
        .filter(|_| rel.coverage.constraints.is_proven())
        .map(|fk| {
            let referenced_table =
                format_reference(&fk.referenced_schema, &fk.referenced_table, selected_schema);
            (
                pg_quote_ident(&fk.name),
                SnapshotForeignKey {
                    columns: fk.columns.clone(),
                    referenced_table,
                    referenced_columns: fk.referenced_columns.clone(),
                    on_delete: fk.on_delete.clone(),
                    on_update: fk.on_update.clone(),
                    validated: fk.validated,
                    deferrable: fk.deferrable,
                },
            )
        })
        .collect();
    let check_constraints = rel
        .check_constraints
        .values()
        .filter(|_| rel.coverage.constraints.is_proven())
        .map(|check| {
            (
                pg_quote_ident(&check.name),
                SnapshotCheck {
                    definition: check.definition.clone(),
                    validated: check.validated,
                },
            )
        })
        .collect();
    let unique_constraints = rel
        .unique_constraints
        .values()
        .filter(|_| rel.coverage.constraints.is_proven())
        .map(|unique| {
            (
                pg_quote_ident(&unique.name),
                SnapshotKeyConstraint {
                    columns: unique.columns.iter().map(|c| pg_quote_ident(c)).collect(),
                },
            )
        })
        .collect();
    let indexes = rel
        .indexes
        .values()
        .filter(|_| rel.coverage.indexes.is_proven() && rel.coverage.columns.is_proven())
        .map(|index| (pg_quote_ident(&index.name), convert_index(index)))
        .collect();
    SnapshotTable {
        row_security: auxiliary::row_security(rel),
        relation_kind,
        partition_of: rel
            .partition_of
            .as_ref()
            .filter(|_| rel.coverage.partitions.is_proven())
            .map(|(s, t)| format_reference(s, t, selected_schema)),
        inherited_from: rel
            .inherited_from
            .iter()
            .filter(|_| rel.coverage.partitions.is_proven())
            .map(|(s, t)| format_reference(s, t, selected_schema))
            .collect(),
        has_descendants: partitions.has_descendants(rel),
        omitted_partition_leaves: None,
        comment: rel.comment.clone(),
        columns: rel.coverage.columns.is_proven().then_some(columns),
        primary_key,
        foreign_keys,
        check_constraints,
        unique_constraints,
        indexes,
        triggers: auxiliary::triggers(rel),
        physical_partition: rel
            .partition_key
            .as_ref()
            .filter(|_| rel.coverage.partitions.is_proven())
            .map(|key| {
                let (default_only, default_only_direct_child) = partitions.default_only(rel);
                SnapshotPartition {
                    key: key.clone(),
                    default_only,
                    default_only_requires_leaf: true,
                    default_only_direct_child,
                }
            }),
    }
}
