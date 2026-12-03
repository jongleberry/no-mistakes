//! Adapt a static `SchemaState` into today's `SchemaCatalog`.
use super::build;
use super::model::CatalogCoverage;
use super::snapshot::{
    Snapshot, SnapshotCheck, SnapshotColumn, SnapshotForeignKey, SnapshotIndex, SnapshotIndexKey,
    SnapshotKeyConstraint, SnapshotPartition, SnapshotPrimaryKey, SnapshotTable,
};
use super::SchemaCatalog;
use anyhow::Result;
use no_mistakes_postgres_sql::{
    SchemaColumn, SchemaGeneratedKind, SchemaIndex, SchemaRelation, SchemaRelationKind, SchemaState,
};
use std::collections::BTreeMap;

mod quote;
use quote::{format_reference, format_relation_key, pg_quote_ident};

/// Build a `SchemaCatalog` from a replayed `SchemaState`.
///
/// When `schema` is `Some`, only relations in that schema are projected and keyed
/// by bare identifier (matching `no-mistakes postgres catalog --schema <schema>`).
/// When `schema` is `None`, all persistent relations are projected; `public` tables
/// use bare keys and non-`public` tables are schema-qualified.
pub(super) fn from_schema_state(
    state: &SchemaState,
    schema: Option<&str>,
) -> Result<SchemaCatalog> {
    let mut tables = BTreeMap::new();
    for ((rel_schema, rel_name), rel) in &state.relations {
        if rel.temporary
            || rel_schema == "pg_temp"
            || !matches!(
                rel.kind,
                SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
            )
        {
            continue;
        }
        if schema.is_some_and(|target| rel_schema != target) {
            continue;
        }
        let table_key = format_relation_key(rel_schema, rel_name, schema);
        tables.insert(table_key, convert_table(state, rel, schema));
    }
    let snapshot = Snapshot {
        coverage: CatalogCoverage::Complete,
        schema: schema.map(str::to_owned),
        tables,
        ..Default::default()
    };
    build::from_snapshot("<static-schema>", snapshot)
}

fn convert_table(
    state: &SchemaState,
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
        .map(|(index, col)| (col.name.clone(), convert_column(col, (index + 1) as u32)))
        .collect();
    let primary_key = rel.primary_key.as_ref().map(|pk| SnapshotPrimaryKey {
        columns: pk.columns.clone(),
    });
    let foreign_keys = rel
        .foreign_keys
        .values()
        .map(|fk| {
            let referenced_table = format_reference(
                &fk.referenced_schema,
                &fk.referenced_table,
                &rel.schema,
                selected_schema,
            );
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
        .map(|index| (pg_quote_ident(&index.name), convert_index(index)))
        .collect();
    SnapshotTable {
        row_security: None,
        relation_kind,
        partition_of: rel
            .partition_of
            .as_ref()
            .map(|(s, t)| format_reference(s, t, &rel.schema, selected_schema)),
        inherited_from: rel
            .inherited_from
            .iter()
            .map(|(s, t)| format_reference(s, t, &rel.schema, selected_schema))
            .collect(),
        has_descendants: Some(state.has_descendants(&rel.schema, &rel.name)),
        omitted_partition_leaves: None,
        comment: rel.comment.clone(),
        columns,
        primary_key,
        foreign_keys,
        check_constraints,
        unique_constraints,
        indexes,
        triggers: BTreeMap::new(),
        physical_partition: rel.partition_key.as_ref().map(|key| SnapshotPartition {
            key: key.clone(),
            default_only: None,
        }),
    }
}

fn convert_column(col: &SchemaColumn, ordinal_position: u32) -> SnapshotColumn {
    SnapshotColumn {
        data_type: col.data_type.clone(),
        nullable: col.nullable,
        default_expression: col.default_expression.clone(),
        generated: col.generated.map(|kind| match kind {
            SchemaGeneratedKind::Stored => "stored".to_string(),
            SchemaGeneratedKind::Virtual => "virtual".to_string(),
        }),
        generated_expression: col.generated_expression.clone(),
        identity: col.identity.map(|kind| kind.pg_code().to_string()),
        comment: col.comment.clone(),
        ordinal_position,
    }
}

fn convert_index(index: &SchemaIndex) -> SnapshotIndex {
    SnapshotIndex {
        immediate: Some(true),
        live: Some(true),
        access_method: index.access_method.clone(),
        unique: index.unique,
        primary: index.primary,
        constraint_backed: index.constraint_backed,
        attached_partition: None,
        valid: true,
        ready: true,
        keys: index
            .keys
            .iter()
            .map(|key| SnapshotIndexKey {
                ordering_supported: Some(key.ordering_supported),
                column: key.column.clone(),
                expression: key
                    .column
                    .as_deref()
                    .map_or_else(|| key.expression.clone(), pg_quote_ident),
                descending: key.descending,
                nulls_first: key.nulls_first,
            })
            .collect(),
        predicate: index.predicate.clone(),
        definition: index.definition.clone(),
    }
}
