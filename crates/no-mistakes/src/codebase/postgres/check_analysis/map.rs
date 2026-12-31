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
#[doc(hidden)]
pub struct PostgresMapFacts {
    pub(crate) django:
        BTreeMap<Vec<String>, Arc<Vec<no_mistakes_postgres_sql::SqlSchemaFileFacts>>>,
    pub(crate) deferred_warnings: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>,
    #[doc(hidden)]
    pub prepared: PreparedPostgresFacts,
    pub(crate) catalog_projection_paths: BTreeMap<String, Option<String>>,
    pub(crate) partial_catalogs: std::collections::BTreeSet<String>,
    pub(crate) migration_histories: Arc<HistoryCache>,
    pub(crate) catalogs: BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>>,
}

static EMPTY: LazyLock<PostgresMapFacts> = LazyLock::new(PostgresMapFacts::default);

impl CheckFactMap {
    #[doc(hidden)]
    pub fn django_migrations(
        &self,
        projects: &[String],
    ) -> Option<&[no_mistakes_postgres_sql::SqlSchemaFileFacts]> {
        self.postgres_map()
            .django
            .get(projects)
            .map(|files| files.as_slice())
    }

    pub(crate) fn with_django(
        mut self,
        files: BTreeMap<Vec<String>, Arc<Vec<no_mistakes_postgres_sql::SqlSchemaFileFacts>>>,
    ) -> Self {
        if !files.is_empty() {
            let mut map = self.postgres_map().clone();
            map.django = files;
            self.postgres_payload = map.into_payload();
        }
        self
    }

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

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn has_transformed_literal_parse_error(&self, path: &Path) -> bool {
        use super::super::sql_identifier_syntax::literal_projection::ProjectedLiteral;
        self.ts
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

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn file_direct_sql_state(&self, path: &Path) -> Option<(bool, bool)> {
        self.ts.get(path).map(|file| {
            let pg = file.postgres();
            (
                pg.embedded_sql.is_empty(),
                pg.sql_identifier_syntax.policy_direct.get().is_some(),
            )
        })
    }

    fn postgres_map(&self) -> &PostgresMapFacts {
        self.postgres_payload.as_ref().map_or_else(
            || &*EMPTY,
            |facts| facts.downcast_ref().expect("Postgres request fact payload"),
        )
    }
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
