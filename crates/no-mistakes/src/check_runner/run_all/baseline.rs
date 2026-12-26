use super::prepared::PreparedCheckInputs;
use anyhow::Result;
pub(super) use no_mistakes::check_ratchet::BaselineWriteMode;
use no_mistakes::check_ratchet::{
    build_legacy_ownerless_graph, BaselineCoverage, BaselineRun, LegacyOwnerlessGraphInputs,
};
use no_mistakes::codebase::{
    analysis_session::AnalysisSession,
    check_facts::{CheckFactMap, CheckFactPlan},
    dependencies::graph::{DepGraph, GraphBuildPlan, PreparedGraphConfig},
    rules::disable_directive_audit::PreparedDisableDirectives,
    ts_source::SourceStore,
};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

pub(super) fn prepare_after_collect(
    root: &Path,
    prepared: &PreparedCheckInputs,
    (needs_graph, plan, prepared_graph): (
        bool,
        Option<GraphBuildPlan>,
        Option<&PreparedGraphConfig>,
    ),
    (has_baseline, include_sql_verdicts): (bool, bool),
    facts: &mut CheckFactMap,
    session: Arc<AnalysisSession>,
) -> Option<Arc<DepGraph>> {
    if has_baseline {
        facts.enable_baseline_evidence();
    }
    if include_sql_verdicts || no_mistakes::codebase::postgres::has_sql_advice(&prepared.config) {
        facts.enable_sql_verdicts();
    }
    if !needs_graph {
        return None;
    }
    build_legacy_ownerless_graph(
        LegacyOwnerlessGraphInputs {
            root,
            tsconfig: &prepared.tsconfig,
            tsconfig_catalog: &prepared.tsconfig_catalog,
            plan: plan?,
            config_path: prepared.config_path.as_deref(),
            facts,
            playwright: prepared.playwright.as_ref(),
            prepared: prepared_graph?,
        },
        session,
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

pub(super) fn finish_empty(
    session: &AnalysisSession,
    config: &NoMistakesConfig,
    include_suppressed: bool,
    include_sql_verdicts: bool,
    deadlines: Option<
        &Arc<
            no_mistakes::codebase::testing_analysis::integration::PreparedIntegrationRunnerConfigs,
        >,
    >,
    baseline: Option<BaselineRun>,
) -> Result<super::CheckResults> {
    super::fact_collection::release_extract_programs(session);
    let mut results = empty_results(config, include_suppressed, include_sql_verdicts);
    results.runner_config_deadlines =
        deadlines.map(|plan| plan.deadline_evidence(&Default::default()));
    results.finish_baseline(baseline, BaselineCoverage::Incomplete)?;
    Ok(results)
}

pub(super) struct FinalizeBaseline<'a> {
    pub(super) config: &'a NoMistakesConfig,
    pub(super) facts: &'a CheckFactMap,
    pub(super) graph_plan: Option<GraphBuildPlan>,
    pub(super) graph: Option<&'a DepGraph>,
    pub(super) sources: &'a SourceStore,
    pub(super) session: &'a AnalysisSession,
    pub(super) live_catalog: bool,
    pub(super) runner_deadline_plan: Option<
        &'a Arc<
            no_mistakes::codebase::testing_analysis::integration::PreparedIntegrationRunnerConfigs,
        >,
    >,
    pub(super) filesystem_files: &'a [PathBuf],
    pub(super) disable_directives: &'a PreparedDisableDirectives,
    pub(super) filesystem_rules_enabled: bool,
    pub(super) discover_duration: std::time::Duration,
    pub(super) facts_duration: std::time::Duration,
    pub(super) include_suppressed: bool,
    pub(super) include_sql_verdicts: bool,
}

pub(super) fn finalize(
    root: &Path,
    domain_checks: crate::check_parallel::DomainResults,
    baseline: Option<BaselineRun>,
    mut coverage: BaselineCoverage,
    inputs: FinalizeBaseline<'_>,
) -> Result<super::CheckResults> {
    let completed = super::results::retain_domain_checks(inputs.session, domain_checks);
    let mut results = super::results::finalize_domain_checks(super::results::FinalizeInput {
        root,
        facts: inputs.facts,
        graph_plan: inputs.graph_plan,
        runner_config_deadlines: inputs
            .runner_deadline_plan
            .map(|plan| plan.deadline_evidence(inputs.facts)),
        config: inputs.config,
        filesystem_files: inputs.filesystem_files,
        disable_directives: inputs.disable_directives,
        sources: inputs.sources,
        filesystem_rules_enabled: inputs.filesystem_rules_enabled,
        react_warning: None,
        discover_duration: inputs.discover_duration,
        facts_duration: inputs.facts_duration,
        completed,
        include_suppressed: inputs.include_suppressed,
        unproven_member_query_sql: inputs.facts.unproven_member_query_sql(),
        sql_verdicts: inputs.facts.sql_verdicts(),
        include_sql_verdicts: inputs.include_sql_verdicts,
        session: inputs.session,
    })?;
    let mut failures = inputs.session.check_failures();
    for failure in &mut failures {
        no_mistakes::codebase::syntax_errors::shorten(root, failure);
        if failure.consumer == no_mistakes::codebase::rules::finite_set_consistency::RULE_ID
            || failure.message == no_mistakes::codebase::dependencies::extract::VALUE_FLOW_EXCLUDED
            || failure
                .message
                .starts_with(no_mistakes::codebase::dotnet::MALFORMED_SLNX_PREFIX)
        {
            if let Some(file) = &failure.file {
                results.warnings.push(format!(
                    "{} `{}`: {}",
                    failure.consumer,
                    no_mistakes::invocation::RepoPath::slash_os_display(file),
                    failure.message
                ));
                results.analysis_warning_count += 1;
            }
        }
    }
    results.incomplete.extend(failures);
    coverage.set_runner_directory_covered(inputs.session.runner_bare_required_covered());
    coverage.set_live_catalog(inputs.live_catalog);
    coverage.resolve_legacy_ownerless(
        inputs.config,
        inputs.facts,
        inputs.graph,
        baseline.as_ref(),
        inputs.sources,
        inputs.live_catalog,
    );
    results.finish_baseline(baseline, coverage)?;
    results.apply_entry_messages(root, inputs.config)?;
    Ok(results)
}
