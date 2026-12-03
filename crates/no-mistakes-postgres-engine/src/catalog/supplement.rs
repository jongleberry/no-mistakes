use super::from_state::{format_relation_key, snapshot_from_state};
use super::snapshot::{Snapshot, SnapshotColumn};
use super::{build, load, CatalogCoverage, SchemaCatalog};
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaProvenance, SchemaRelation, SchemaState,
};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct ColumnConflict {
    pub object: String,
    pub migration: SchemaProvenance,
    pub field: &'static str,
    pub migration_value: serde_json::Value,
    pub catalog_value: serde_json::Value,
}

pub struct ColumnSupplement {
    pub catalog: SchemaCatalog,
    pub conflicts: Vec<ColumnConflict>,
    pub warning: Option<String>,
}

/// Supplement column facts using a saved catalog within the same schema scope.
/// Conflicts remain available to the caller independently of the resulting catalog.
pub fn supplement_columns_from_file(
    state: &SchemaState,
    schema: Option<&str>,
    root: &Path,
    raw_path: &str,
    sources: &dyn SourceAccess,
) -> Result<ColumnSupplement> {
    let baseline = snapshot_from_state(state, schema);
    let result = load::read_snapshot(root, raw_path, sources).and_then(|(path, source, _)| {
        ensure!(
            source.schema.as_deref() == schema && source.coverage == CatalogCoverage::Complete,
            "expected a complete catalog with the same schema scope"
        );
        let mut combined = baseline.clone();
        let conflicts = merge_columns(state, &mut combined, source);
        let catalog = build::from_snapshot(&path.display().to_string(), combined)?;
        Ok(ColumnSupplement {
            catalog,
            conflicts,
            warning: None,
        })
    });
    match result {
        Ok(supplement) => Ok(supplement),
        Err(error) => Ok(ColumnSupplement {
            catalog: build::from_snapshot("<static-schema>", baseline)?,
            conflicts: Vec::new(),
            warning: Some(format!("Ignoring schema catalog {raw_path}: {error}")),
        }),
    }
}

fn merge_columns(
    state: &SchemaState,
    baseline: &mut Snapshot,
    mut source: Snapshot,
) -> Vec<ColumnConflict> {
    let mut conflicts = Vec::new();
    for ((schema, name), relation) in &state.relations {
        if relation.temporary
            || baseline
                .schema
                .as_ref()
                .is_some_and(|scope| scope != schema)
        {
            continue;
        }
        let key = format_relation_key(schema, name, baseline.schema.as_deref());
        let Some(table) = baseline.tables.get_mut(&key) else {
            continue;
        };
        let Some(candidate) = source.tables.remove(&key) else {
            continue;
        };
        if relation.coverage.columns.is_proven() {
            compare_columns(relation, &table.columns, &candidate.columns, &mut conflicts);
        } else if table.relation_kind == candidate.relation_kind {
            table.columns = candidate.columns;
        }
    }
    conflicts
}

fn compare_columns(
    relation: &SchemaRelation,
    baseline: &BTreeMap<String, SnapshotColumn>,
    candidate: &BTreeMap<String, SnapshotColumn>,
    conflicts: &mut Vec<ColumnConflict>,
) {
    for column in &relation.columns {
        let proven = &baseline[&column.name];
        let supplied = candidate.get(&column.name);
        record_conflict(
            relation,
            &column.name,
            &column.provenance,
            "dataType",
            serde_json::json!(proven.data_type),
            serde_json::json!(supplied.map(|c| &c.data_type)),
            conflicts,
        );
        if let Some(supplied) = supplied {
            record_conflict(
                relation,
                &column.name,
                &column.provenance,
                "nullable",
                serde_json::json!(proven.nullable),
                serde_json::json!(supplied.nullable),
                conflicts,
            );
        }
    }
    for name in candidate
        .keys()
        .filter(|name| !baseline.contains_key(*name))
    {
        record_conflict(
            relation,
            name,
            &relation.provenance,
            "presence",
            serde_json::json!(false),
            serde_json::json!(true),
            conflicts,
        );
    }
}

fn record_conflict(
    relation: &SchemaRelation,
    column: &str,
    migration: &SchemaProvenance,
    field: &'static str,
    migration_value: serde_json::Value,
    catalog_value: serde_json::Value,
    conflicts: &mut Vec<ColumnConflict>,
) {
    if migration_value != catalog_value {
        let object = [relation.schema.as_str(), relation.name.as_str(), column]
            .map(pg_quote_ident)
            .join(".");
        conflicts.push(ColumnConflict {
            object,
            migration: migration.clone(),
            field,
            migration_value,
            catalog_value,
        });
    }
}

#[cfg(test)]
mod tests;
