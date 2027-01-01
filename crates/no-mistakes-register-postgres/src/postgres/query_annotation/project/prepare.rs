use crate::postgres::{check_analysis::source_demand::source_demanded, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{
    sql_source_prerequisites::{source_error, FailedSqlSources, SqlProjection, SqlSourceKey},
    CheckFileFacts,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{facts::TsFileFacts, FileIdMap};
pub(super) use no_mistakes_postgres_engine::query_annotation::project::prepare::profiles;
use no_mistakes_postgres_engine::query_annotation::project::prepare::{Input, ProfileHost};
use std::path::PathBuf;

#[repr(transparent)]
pub(super) struct Profiles<'a>(pub(super) &'a FileIdMap<CheckFileFacts>);

impl ProfileHost for Profiles<'_> {
    type Facts = TsFileFacts;
    fn files(&self) -> impl Iterator<Item = (&PathBuf, Input<'_, TsFileFacts>)> {
        self.0.iter().map(|(path, file)| {
            let postgres = file.postgres();
            (
                path,
                Input {
                    ts: &file.ts,
                    failed: source_error(file).is_some(),
                    parse_error: file.parse_error.is_some(),
                    query_annotation: &postgres.query_annotation,
                    embedded_sql: &postgres.embedded_sql,
                },
            )
        })
    }
    fn failed_sources(
        &self,
        failed: &[&PathBuf],
        options: &EmbeddedSqlOptions,
    ) -> FailedSqlSources {
        let key = SqlSourceKey::profile(SqlProjection::AnnotationMax, options);
        failed
            .iter()
            .filter(|path| source_demanded(self.0, path, &key))
            .map(|path| normalize_path(path))
            .collect()
    }
}
