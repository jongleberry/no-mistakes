//! Request-owned SQL projections, prepared before rule dispatch.
use super::{EmbeddedSqlOptions, SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

mod batches;
mod embedded;
#[doc(hidden)]
pub mod held;
#[doc(hidden)]
pub mod native_held;
use no_mistakes_postgres_engine::explain_write_rollback;
mod profile_map;
mod sql;
pub(crate) use explain_write_rollback::ExplainWriteRollbackFile;
pub use fragments::PreparedSqlFragment;
pub use no_mistakes_postgres_engine::prepared::supports_non_ts_sql;
pub use no_mistakes_postgres_engine::prepared::{
    csharp_sql, fragments, python_sql, rust_sql, swift_sql,
};
pub use no_mistakes_postgres_engine::prepared::{Entry, PreparationError};
pub use profile_map::ProfileMap;
#[derive(Clone, Default)]
pub struct PreparedPostgresFacts {
    pub(crate) explain_write_rollback: BTreeMap<PathBuf, Entry<ExplainWriteRollbackFile>>,
    #[doc(hidden)]
    pub ratchet_native_files: BTreeMap<PathBuf, super::ratchet::native::RatchetNativeFile>,
    #[doc(hidden)]
    pub held: BTreeMap<PathBuf, Result<Vec<held::Site>, String>>,
    #[doc(hidden)]
    pub native_held: BTreeMap<PathBuf, Result<Vec<native_held::Site>, String>>,
    pub schema: BTreeMap<PathBuf, Entry<SqlSchemaFileFacts>>,
    pub statements: BTreeMap<PathBuf, Entry<Vec<SqlStatementFileFacts>>>,
    pub embedded: ProfileMap<Entry<Vec<SqlStatementFileFacts>>>,
    pub embedded_parse_failures: Vec<EmbeddedSqlParseFailure>,
    #[doc(hidden)]
    pub non_ts_embedded: BTreeMap<(PathBuf, EmbeddedSqlOptions), Arc<super::EmbeddedSqlFileFacts>>,
    pub(crate) ratchet_non_ts: BTreeSet<(PathBuf, EmbeddedSqlOptions)>,
    pub(crate) ratchet_trees: BTreeMap<PathBuf, Arc<tree_sitter::Tree>>,
    pub(crate) ratchet_python_literals: BTreeMap<PathBuf, python_sql::LiteralTokens>,
    pub(crate) fragments: ProfileMap<Entry<Vec<PreparedSqlFragment>>>,
}

pub use no_mistakes_core::codebase::postgres_analysis::EmbeddedSqlParseFailure;

pub(crate) fn prepare(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &CheckFactPlan,
    facts: &CheckFactMap,
) -> PreparedPostgresFacts {
    use super::statement_facts::SqlLocationDemand;
    let demand = if plan.wants_full_sql_locations() {
        SqlLocationDemand::Full
    } else if plan.postgres_conflict_locations {
        SqlLocationDemand::Conflicts
    } else {
        SqlLocationDemand::None
    };
    let mut out = PreparedPostgresFacts::default();
    if plan.postgres_schema
        || plan.postgres_dml
        || !plan.postgres_explain_write_rollback_paths.is_empty()
    {
        sql::collect(root, files, sources, plan, &mut out);
    }
    let non_ts_embedded = plan
        .embedded_sql_rule_ids
        .values()
        .flatten()
        .any(|scan| scan.non_ts_application.is_some());
    if !plan.postgres_held_scans.is_empty()
        || plan.postgres_dml
        || plan.postgres_fragments
        || plan.postgres_variants
        || plan.postgres_embedded_query_complexity
        || plan.baseline_ratchet
        || non_ts_embedded
    {
        batches::collect(root, files, sources, plan, facts, demand, &mut out);
    }
    if !plan.postgres_held_scans.is_empty() {
        out.native_held
            .extend(native_held::collect_go(files, sources, plan));
    }
    out
}

impl PreparedPostgresFacts {
    #[doc(hidden)]
    pub fn explain_write_rollback(&self, path: &Path) -> anyhow::Result<&ExplainWriteRollbackFile> {
        entry(self.explain_write_rollback.get(path), path).map(Arc::as_ref)
    }
    pub fn sql_source_not_found(&self, path: &Path) -> bool {
        matches!(self.statements.get(path), Some(Err(error))
            if error.source_kind == Some(std::io::ErrorKind::NotFound))
    }

    pub fn fragments(
        &self,
        path: &Path,
        profile: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&[PreparedSqlFragment]> {
        entry(self.fragments.get(path, profile), path).map(|value| value.as_slice())
    }
    pub fn schema(&self, path: &Path) -> anyhow::Result<&SqlSchemaFileFacts> {
        let value = self.schema.get(path).or_else(|| {
            self.schema
                .get(&no_mistakes_core::codebase::ts_resolver::normalize_path(
                    path,
                ))
        });
        entry(value, path).map(Arc::as_ref)
    }
    pub(crate) fn readable_schema(
        &self,
        path: &Path,
    ) -> anyhow::Result<Option<&SqlSchemaFileFacts>> {
        let value = self.schema.get(path).or_else(|| {
            self.schema
                .get(&no_mistakes_core::codebase::ts_resolver::normalize_path(
                    path,
                ))
        });
        Ok(known_entry(value, path)?.as_ref().ok().map(Arc::as_ref))
    }
    pub(crate) fn readable_statements(
        &self,
        path: &Path,
        profile: Option<&EmbeddedSqlOptions>,
    ) -> anyhow::Result<Option<&[SqlStatementFileFacts]>> {
        let value = match profile {
            Some(profile) => self.embedded.get(path, profile),
            None => self.statements.get(path),
        };
        Ok(known_entry(value, path)?
            .as_ref()
            .ok()
            .map(|value| value.as_slice()))
    }
    pub fn statements(
        &self,
        path: &Path,
        profile: Option<&EmbeddedSqlOptions>,
    ) -> anyhow::Result<&[SqlStatementFileFacts]> {
        let value = match profile {
            Some(profile) => self.embedded.get(path, profile),
            None => self.statements.get(path),
        };
        entry(value, path).map(|value| value.as_slice())
    }
}
fn known_entry<'a, T>(value: Option<&'a Entry<T>>, path: &Path) -> anyhow::Result<&'a Entry<T>> {
    value.ok_or_else(|| {
        anyhow::anyhow!(
            "prepared PostgreSQL facts are missing for {}",
            path.display()
        )
    })
}
fn entry<'a, T>(value: Option<&'a Entry<T>>, path: &Path) -> anyhow::Result<&'a Arc<T>> {
    known_entry(value, path)?
        .as_ref()
        .map_err(|error| anyhow::anyhow!(error.message.to_string()))
}

#[cfg(test)]
mod tests;

pub(crate) fn write_sql_paths(
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
) -> Vec<PathBuf> {
    let Ok(include) = no_mistakes_core::codebase::rules::path_filter::GlobMatcher::new(
        &plan.postgres_write_sql_include,
        "postgres-no-generated-column-writes include",
    ) else {
        return Vec::new();
    };
    files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "sql"))
        .filter(|path| {
            include.is_match(&no_mistakes_core::codebase::ts_source::relative_slash_path(
                root, path,
            ))
        })
        .cloned()
        .collect()
}
