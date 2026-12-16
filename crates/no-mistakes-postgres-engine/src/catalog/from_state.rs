//! Adapt a static `SchemaState` into today's `SchemaCatalog`.
use super::model::CatalogCoverage;
use super::snapshot::{
    Snapshot, SnapshotCheck, SnapshotForeignKey, SnapshotKeyConstraint, SnapshotPrimaryKey,
    SnapshotTable,
};
use super::{build, SchemaCatalog};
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
pub(crate) use objects::normalize_type;
pub(super) use objects::{convert_column, convert_index, format_data_type};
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
    let mut relation_facts_proven = true;
    for ((rel_schema, rel_name), rel) in &state.relations {
        if rel.temporary
            || rel.kind == SchemaRelationKind::ForeignTable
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
            relation_facts_proven &= rel.coverage.all_proven();
            tables.insert(key, convert_table(&partitions, rel, schema));
        } else if let Some(view) = auxiliary::view(rel, schema) {
            relation_facts_proven &= !view.definition.is_empty()
                && (!view.materialized || rel.coverage.indexes.is_proven());
            views.insert(key, view);
        } else {
            relation_facts_proven = false;
        }
    }
    let relations_proven = relation_facts_proven && !state.has_relation_opacity();
    let audit_relations = relation_facts_proven && !state.has_relation_audit_opacity();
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
        relation_coverage: Some(if audit_relations {
            CatalogCoverage::Complete
        } else {
            CatalogCoverage::Partial
        }),
        table_names_proven: relation_facts_proven && !state.has_table_name_opacity(),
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
        .filter(|_| rel.coverage.primary_key_proven())
        .map(|pk| SnapshotPrimaryKey {
            columns: pk.columns.clone(),
        });
    let foreign_keys = rel
        .foreign_keys
        .values()
        .filter(|_| rel.coverage.non_primary_constraints_proven())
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
        .filter(|check| check.is_proven(&rel.coverage))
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
        .filter(|_| rel.coverage.non_primary_constraints_proven())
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
        varchar_operators: Default::default(),
        visible_varchar_comparison: false,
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
        physical_partition: partitions.physical_partition(rel),
    }
}
