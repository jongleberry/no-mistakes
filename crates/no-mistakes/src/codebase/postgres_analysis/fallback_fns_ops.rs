use super::types::{
    CatalogCheckInputs, CatalogCheckProjection, DirectiveSqlSite, EmbeddedSqlParseFailure,
    SqlAdvisoryOwner,
};
use super::verdict::SqlObligationVerdict;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{options::EmbeddedSqlOptions, SchemaCatalog};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn missing_catalog<'a>(_: &'a CheckFactMap, _: &str) -> Result<&'a SchemaCatalog> {
    bail!("Postgres analysis hooks are not registered")
}
pub(super) fn prepare_rule_sql_facts(
    _: &Path,
    _: &[PathBuf],
    _: Arc<SourceStore>,
    _: &NoMistakesConfig,
    _: &[&str],
) -> Result<CheckFactMap> {
    Ok(CheckFactMap::default())
}
pub(super) fn prepare_embedded_sql_facts(
    _: &Path,
    _: &[PathBuf],
    _: Arc<SourceStore>,
    _: Vec<EmbeddedSqlOptions>,
    _: Vec<String>,
) -> CheckFactMap {
    CheckFactMap::default()
}
pub(super) fn noop_warnings(_: &Path, _: &CheckFactMap) -> Vec<String> {
    Vec::new()
}
pub(super) fn noop_parse_failures(_: &CheckFactMap) -> &[EmbeddedSqlParseFailure] {
    &[]
}
pub(super) fn noop_has_path(_: &CheckFactMap, _: &Path) -> bool {
    false
}
pub(super) fn noop_has_projections(_: &CheckFactMap) -> bool {
    false
}
pub(super) fn noop_catalog_checks(
    _: CatalogCheckInputs<'_>,
) -> Result<Option<CatalogCheckProjection>> {
    Ok(None)
}
pub(super) fn noop_report_path<'a>(_: &'a CheckFactMap, alias: &'a str) -> &'a str {
    alias
}
pub(super) fn noop_matches_path(_: &CheckFactMap, _: &str, _: &dyn Fn(&Path) -> bool) -> bool {
    true
}
pub(super) fn noop_deferred_warnings(_: &CheckFactMap) -> Vec<String> {
    Vec::new()
}
pub(super) fn noop_display_line(
    _: &CheckFactMap,
    _: &Path,
    _: &SqlObligationVerdict,
) -> Option<usize> {
    None
}
pub(super) fn noop_advisory_owners(
    _: &CheckFactMap,
    _: &SqlObligationVerdict,
) -> Vec<(SqlAdvisoryOwner, String, Option<String>)> {
    Vec::new()
}
pub(super) fn noop_directive_sites(
    _: &CheckFactMap,
    _: &Path,
    _: &str,
    _: usize,
    _: &[EmbeddedSqlOptions],
    _: &SourceStore,
) -> Vec<DirectiveSqlSite> {
    Vec::new()
}
pub(super) fn noop_rule_flag(_: &str) -> bool {
    false
}
pub(super) fn noop_config_rule(_: &NoMistakesConfig, _: &RuleDef) -> bool {
    false
}
pub(super) fn noop_config_plan(_: &NoMistakesConfig, _: &mut CheckFactPlan) -> Result<()> {
    Ok(())
}
pub(super) fn noop_catalog_supplement(
    _: &NoMistakesConfig,
    _: &mut CheckFactPlan,
    _: bool,
) -> Result<()> {
    Ok(())
}
pub(super) fn noop_options(_: &NoMistakesConfig, _: &[&str]) -> Result<Vec<EmbeddedSqlOptions>> {
    Ok(Vec::new())
}
pub(super) fn noop_paths(_: &NoMistakesConfig, _: &[&str]) -> Result<Vec<String>> {
    Ok(Vec::new())
}
pub(super) fn noop_helper_files(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    Ok(Vec::new())
}
pub(super) fn noop_write_sql_paths(_: &Path, _: &[PathBuf], _: &CheckFactPlan) -> Vec<PathBuf> {
    Vec::new()
}
pub(super) fn noop_source_matcher(
    _: &NoMistakesConfig,
    _: &RuleDef,
) -> Result<super::hooks::SourceMatcher> {
    Ok(Box::new(|_, _| true))
}
