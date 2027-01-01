use super::super::{prepared::PreparedPostgresFacts, SchemaCatalog};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::postgres_analysis::MapPayload;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_engine::HistoryCache;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, LazyLock},
};

mod access;
mod fragments;
mod postgres_catalog;
mod postgres_readable;
mod sql_locations;
#[cfg(any(test, feature = "test-support"))]
mod test_accessors;
pub(crate) use access::{embedded_sql, postgres_statements};
pub(super) use access::{
    postgres_schema_file, proven_query_annotation_prefix, query_annotation_prefix,
};
pub(super) use fragments::postgres_fragments;
pub use no_mistakes_core::codebase::check_facts::{SqlApplicationFacts, SqlFactContext};
pub(crate) use postgres_catalog::deferred_postgres_warnings;
pub(super) use postgres_catalog::{
    catalog_matches_path, catalog_projection_path, catalog_report_path, has_catalog_projections,
    postgres_ordering_catalog, postgres_schema_catalog, report_deferred_type,
    validate_saved_catalog_version, with_catalog_projections,
};
pub(super) use postgres_readable::{postgres_readable_schema, postgres_readable_statements};
pub(super) use sql_locations::{prepared_low_sql_display_line, resolve_verdict_path};
#[cfg(any(test, feature = "test-support"))]
pub(super) use test_accessors::{postgres_catalogs_mut, postgres_mut};

#[derive(Clone, Default)]
#[doc(hidden)]
pub struct PostgresMapFacts {
    pub(crate) deferred_warnings: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>,
    #[doc(hidden)]
    pub prepared: PreparedPostgresFacts,
    pub(crate) catalog_projection_paths: BTreeMap<String, Option<String>>,
    pub(crate) partial_catalogs: std::collections::BTreeSet<String>,
    pub(crate) migration_histories: Arc<HistoryCache>,
    pub(crate) catalogs: BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>>,
}

static EMPTY: LazyLock<PostgresMapFacts> = LazyLock::new(PostgresMapFacts::default);

pub(super) fn postgres(facts: &CheckFactMap) -> &PreparedPostgresFacts {
    &postgres_map(facts).prepared
}

pub(super) fn migration_histories(facts: &CheckFactMap) -> &HistoryCache {
    &postgres_map(facts).migration_histories
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn insert_postgres_schema_file(
    facts: &mut CheckFactMap,
    path: std::path::PathBuf,
    schema: Arc<crate::postgres::SqlSchemaFileFacts>,
) {
    let needs_owned = facts
        .postgres_payload
        .as_ref()
        .is_none_or(|payload| Arc::strong_count(payload) != 1);
    if needs_owned {
        facts.postgres_payload = Some(Arc::new(postgres_map(facts).clone()));
    }
    let map: &mut PostgresMapFacts = Arc::get_mut(facts.postgres_payload.as_mut().unwrap())
        .unwrap()
        .downcast_mut()
        .expect("Postgres request fact payload");
    map.prepared.schema.insert(path, Ok(schema));
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn has_transformed_literal_parse_error(facts: &CheckFactMap, path: &Path) -> bool {
    use super::super::sql_identifier_syntax::literal_projection::ProjectedLiteral;
    use crate::CheckFileFactsPostgresExt as _;
    facts
        .ts
        .get(path)
        .and_then(|file| {
            file.postgres()
                .sql_identifier_syntax
                .transformed_literals
                .get()
        })
        .is_some_and(|map| {
            map.values()
                .any(|lit| matches!(lit, ProjectedLiteral::Direct(Err(()))))
        })
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn file_direct_sql_state(facts: &CheckFactMap, path: &Path) -> Option<(bool, bool)> {
    use crate::CheckFileFactsPostgresExt as _;
    facts.ts.get(path).map(|file| {
        let pg = file.postgres();
        (
            pg.embedded_sql.is_empty(),
            pg.sql_identifier_syntax.policy_direct.get().is_some(),
        )
    })
}

pub(super) fn postgres_map(facts: &CheckFactMap) -> &PostgresMapFacts {
    facts.postgres_payload.as_ref().map_or_else(
        || &*EMPTY,
        |payload| {
            payload
                .downcast_ref()
                .expect("Postgres request fact payload")
        },
    )
}

impl PostgresMapFacts {
    #[doc(hidden)]
    pub fn into_payload(self) -> MapPayload {
        Some(Arc::new(self))
    }
}

pub(crate) fn prepare(
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    map: &CheckFactMap,
) -> MapPayload {
    let catalogs =
        super::super::load_schema_catalogs(root, sources, &plan.postgres_schema_catalog_paths);
    let prepared = super::super::prepared::prepare(root, &map.files, sources, plan, map);
    PostgresMapFacts {
        prepared,
        catalogs,
        ..Default::default()
    }
    .into_payload()
}
