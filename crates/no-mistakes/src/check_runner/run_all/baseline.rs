use super::prepared::PreparedCheckInputs;
use anyhow::Result;
pub(super) use no_mistakes::check_ratchet::BaselineWriteMode;
use no_mistakes::check_ratchet::{BaselineCoverage, BaselineRun};
use no_mistakes::codebase::{
    analysis_session::AnalysisSession, check_facts::CheckFactPlan,
    rules::disable_directive_audit::PreparedDisableDirectives, ts_source::SourceStore,
};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) fn load_baseline(
    root: &Path,
    prepared: &PreparedCheckInputs,
    sources: &SourceStore,
    mode: BaselineWriteMode,
) -> Result<Option<BaselineRun>> {
    BaselineRun::load(
        root,
        sources,
        &prepared.visible_paths,
        prepared.config.baseline_ratchet.as_deref(),
        mode,
    )
}

pub(super) fn coverage(
    baseline: Option<&BaselineRun>,
    config: &NoMistakesConfig,
    plan: &CheckFactPlan,
    files: &[PathBuf],
    session: &AnalysisSession,
    directives: &PreparedDisableDirectives,
) -> Result<BaselineCoverage> {
    baseline
        .map(|baseline| baseline.coverage(config, plan, files, session, directives))
        .transpose()
        .map(|coverage| coverage.unwrap_or(BaselineCoverage::Incomplete))
}

pub(super) fn empty_results(
    config: &NoMistakesConfig,
    include_suppressed: bool,
    include_sql_verdicts: bool,
) -> super::CheckResults {
    let mut results = super::CheckResults::empty_with_config(config);
    results.include_suppressed = include_suppressed;
    results.include_sql_verdicts = include_sql_verdicts;
    results
}

pub(super) fn finish_incomplete(
    results: &mut super::CheckResults,
    baseline: Option<BaselineRun>,
) -> Result<()> {
    results.finish_baseline(baseline, BaselineCoverage::Incomplete)
}
