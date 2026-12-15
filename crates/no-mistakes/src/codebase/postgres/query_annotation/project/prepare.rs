use crate::codebase::check_facts::{
    sql_source_prerequisites::{source_error, FailedSqlSources, SqlProjection, SqlSourceKey},
    CheckFileFacts,
};
use crate::codebase::postgres::{
    check_analysis::source_demand::source_demanded, EmbeddedSqlOptions,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{facts::TsFileFacts, FileIdMap};
pub(super) use no_mistakes_postgres_engine::query_annotation::project::prepare::profiles;
use no_mistakes_postgres_engine::query_annotation::project::prepare::{Input, ProfileHost};
use std::path::PathBuf;

impl ProfileHost for FileIdMap<CheckFileFacts> {
    type Facts = TsFileFacts;
    fn files(&self) -> impl Iterator<Item = (&PathBuf, Input<'_, TsFileFacts>)> {
        self.iter().map(|(path, file)| {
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
            .filter(|path| source_demanded(self, path, &key))
            .map(|path| normalize_path(path))
            .collect()
    }
}
