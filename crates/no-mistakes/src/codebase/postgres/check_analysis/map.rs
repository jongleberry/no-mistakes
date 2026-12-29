use super::super::{prepared::PreparedPostgresFacts, SchemaCatalog};
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::postgres_analysis::MapPayload;
use crate::codebase::ts_source::SourceStore;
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
mod sql_verdicts;
#[cfg(any(test, feature = "test-support"))]
mod test_accessors;
pub use sql_verdicts::{SqlApplicationFacts, SqlFactContext};

#[derive(Clone, Default)]
pub(crate) struct PostgresMapFacts {
    pub(crate) deferred_warnings: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>,
    pub(crate) prepared: PreparedPostgresFacts,
    pub(crate) catalog_projection_paths: BTreeMap<String, Option<String>>,
    pub(crate) partial_catalogs: std::collections::BTreeSet<String>,
    pub(crate) migration_histories: Arc<HistoryCache>,
    pub(crate) catalogs: BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>>,
}

static EMPTY: LazyLock<PostgresMapFacts> = LazyLock::new(PostgresMapFacts::default);

impl CheckFactMap {
    #[doc(hidden)]
    pub fn postgres(&self) -> &PreparedPostgresFacts {
        &self.postgres_map().prepared
    }

    #[doc(hidden)]
    pub fn migration_histories(&self) -> &HistoryCache {
        &self.postgres_map().migration_histories
    }

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn insert_postgres_schema_file(
        &mut self,
        path: std::path::PathBuf,
        schema: Arc<crate::codebase::postgres::SqlSchemaFileFacts>,
    ) {
        let needs_owned = self
            .postgres_payload
            .as_ref()
            .is_none_or(|facts| Arc::strong_count(facts) != 1);
        if needs_owned {
            self.postgres_payload = Some(Arc::new(self.postgres_map().clone()));
        }
        let map: &mut PostgresMapFacts = Arc::get_mut(self.postgres_payload.as_mut().unwrap())
            .unwrap()
            .downcast_mut()
            .expect("Postgres request fact payload");
        map.prepared.schema.insert(path, Ok(schema));
    }

    fn postgres_map(&self) -> &PostgresMapFacts {
        self.postgres_payload.as_ref().map_or_else(
            || &*EMPTY,
            |facts| facts.downcast_ref().expect("Postgres request fact payload"),
        )
    }
}

impl PostgresMapFacts {
    pub(crate) fn into_payload(self) -> MapPayload {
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
