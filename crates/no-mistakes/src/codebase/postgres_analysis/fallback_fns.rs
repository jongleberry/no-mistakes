use super::types::{
    FileInput, FilePayload, LiteralSupport, MapPayload, RatchetSqlSite, RecoveryPath,
    UnprovenMemberQuerySite,
};
use super::verdict::SqlObligationVerdict;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan, CheckFactVariant, CheckFileFacts};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::{FileIdMap, SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    options::EmbeddedSqlOptions, EmbeddedSqlFileFacts, SqlStatementFileFacts,
};
use std::path::Path;
use std::sync::Arc;

pub(super) fn collect_program(
    sources: Option<&SourceStore>,
    variant: &CheckFactVariant<'_>,
    input: FileInput<'_, '_>,
    owned_source: Option<Arc<str>>,
) -> CheckFileFacts {
    crate::codebase::check_facts::collect_with_postgres(
        sources,
        variant,
        input,
        owned_source,
        false,
        |_| FilePayload::default(),
    )
}
pub(super) fn retain_source(_: &Path, _: &Path, _: &CheckFactPlan) -> bool {
    false
}
pub(super) fn recover_program(_: FileInput<'_, '_>, _: RecoveryPath) -> FilePayload {
    FilePayload::default()
}
pub(super) fn failed_source(_: &Path, _: &Path, _: &CheckFactPlan) -> FilePayload {
    FilePayload::default()
}
pub(super) fn project(
    _: &AnalysisSession,
    _: &Path,
    _: &SourceStore,
    _: Option<&TsConfigCatalog>,
    _: &mut FileIdMap<CheckFileFacts>,
    _: LiteralSupport<'_>,
) -> u32 {
    0
}
pub(super) fn prepare(
    _: &Path,
    _: &SourceStore,
    _: &CheckFactPlan,
    _: &CheckFactMap,
) -> MapPayload {
    None
}
pub(super) fn count_unproven(_: &FileIdMap<Arc<CheckFileFacts>>) -> u32 {
    0
}
pub(super) fn unproven_sites(
    _: &Path,
    _: &FileIdMap<Arc<CheckFileFacts>>,
) -> Vec<UnprovenMemberQuerySite> {
    Vec::new()
}
pub(super) fn noop_file_flag(_: &CheckFileFacts) -> bool {
    false
}
pub(super) fn literal_import_specifiers(_: &CheckFileFacts, _: bool) -> Vec<String> {
    Vec::new()
}
pub(super) fn configure_plan(_: &Path, _: &NoMistakesConfig, _: &mut CheckFactPlan) -> Result<()> {
    Ok(())
}
pub(super) fn configure_scope(
    _: &Path,
    _: &NoMistakesConfig,
    _: &VisiblePathSnapshot,
    _: &mut CheckFactPlan,
) -> Result<()> {
    Ok(())
}
pub(super) fn ratchet_sites(_: &Path, _: &SourceStore, _: &CheckFactMap) -> Vec<RatchetSqlSite> {
    Vec::new()
}
pub(super) fn ratchet_input_failures(_: &CheckFactMap) -> Vec<CheckFailure> {
    Vec::new()
}
pub(super) fn ratchet_sql_digest(
    _: &Path,
    _: &CheckFactMap,
    _: &SqlObligationVerdict,
) -> Option<String> {
    None
}
pub(super) fn ratchet_sql_line_digest(
    _: &Path,
    _: &CheckFactMap,
    _: usize,
    _: Option<(u32, u32)>,
) -> Option<String> {
    None
}
pub(super) fn missing_embedded<'a>(
    _: &'a CheckFactMap,
    _: &Path,
    _: &EmbeddedSqlOptions,
) -> Result<&'a EmbeddedSqlFileFacts> {
    bail!("Postgres analysis hooks are not registered")
}
pub(super) fn missing_statements<'a>(
    _: &'a CheckFactMap,
    _: &Path,
    _: Option<&EmbeddedSqlOptions>,
) -> Result<&'a [SqlStatementFileFacts]> {
    bail!("Postgres analysis hooks are not registered")
}
pub(super) fn missing_low_embedded<'a>(
    _: &'a CheckFactMap,
    _: &Path,
    _: &EmbeddedSqlOptions,
    _: &str,
    _: usize,
) -> Result<&'a EmbeddedSqlFileFacts> {
    bail!("Postgres analysis hooks are not registered")
}
pub(super) fn missing_low_statements<'a>(
    _: &'a CheckFactMap,
    _: &Path,
    _: &EmbeddedSqlOptions,
    _: &str,
    _: usize,
) -> Result<&'a [SqlStatementFileFacts]> {
    bail!("Postgres analysis hooks are not registered")
}
