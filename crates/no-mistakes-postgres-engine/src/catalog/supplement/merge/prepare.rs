use super::super::coverage::output_key;
use crate::catalog::{build, locations::CatalogLocations, snapshot::Snapshot, CatalogCoverage};
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::SchemaState;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PreparedMerge {
    pub(super) source: Snapshot,
    pub(super) locations: CatalogLocations,
    pub(super) schema: Option<String>,
    pub(super) scope: Option<String>,
    pub(super) observed_index_tables: BTreeSet<String>,
    pub(super) parent_omitted_leaves: BTreeMap<String, u32>,
    pub(super) pg_catalog_relations: Option<BTreeSet<String>>,
}

pub(super) fn prepare(
    state: &SchemaState,
    schema: Option<&str>,
    reference: &str,
    mut source: Snapshot,
    mut locations: CatalogLocations,
) -> Result<PreparedMerge> {
    ensure!(
        source.coverage == CatalogCoverage::Complete
            && schema.is_none_or(|expected| source.schema.as_deref() == Some(expected)),
        "schema catalog {reference} has incompatible coverage or schema scope; regenerate it with `no-mistakes postgres catalog`"
    );
    let scope = source.schema.clone();
    let schema = schema.map(str::to_owned).or_else(|| {
        scope
            .as_deref()
            .filter(|selected| {
                state
                    .relations
                    .values()
                    .all(|relation| relation.temporary || relation.schema == *selected)
                    && state.functions.keys().all(|key| key.schema == *selected)
                    && state.enums.keys().all(|(owner, _)| owner == selected)
                    && state.sequences.keys().all(|(owner, _)| owner == selected)
            })
            .map(str::to_owned)
    });
    // Validate the entire supplied projection before a conflict policy can hide any row.
    build::from_snapshot(reference, source.clone())?;
    if let Some(observed) = scope.as_deref() {
        super::qualify::normalize_enum_type_spellings(&mut source, observed, schema.as_deref());
    }
    if let Some(observed) = scope.as_deref().filter(|_| schema.is_none()) {
        super::qualify::qualify_unscoped_observed_keys(&mut source, &mut locations, observed);
    }
    let replay_schema = schema.as_deref();
    let observed_index_tables = source
        .tables
        .keys()
        .map(|key| output_key(key, scope.as_deref(), replay_schema))
        .collect();
    let pg_catalog_relations = source
        .search_path_evidence
        .get("pg_catalog")
        .cloned()
        .flatten();
    let parent_omitted_leaves = super::super::coverage::parent_omitted_leaves(&source);
    Ok(PreparedMerge {
        source,
        locations,
        schema,
        scope,
        observed_index_tables,
        parent_omitted_leaves,
        pg_catalog_relations,
    })
}
