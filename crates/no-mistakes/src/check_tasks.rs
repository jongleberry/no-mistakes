use anyhow::Result;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::rules::{self, RuleFinding};
use no_mistakes::codebase::unique_exports::{self, PreparedUniqueExportFinding};
use no_mistakes::config::v2::NoMistakesConfig;
use no_mistakes::integration_tests::{self, IntegrationFinding};
use no_mistakes_rule_kernel::run::PreparedRuleFindings;

mod configured;
pub use configured::{queues_configured, rule_configured, unique_exports_configured};
mod filesystem;
mod queues;
mod react;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

pub use filesystem::{filesystem_rules_configured, run_filesystem_rules_check_with_facts};
pub use queues::run_queue_check;
pub use react::run_react_check_with_session;

mod types;
pub use types::CheckTask;

pub fn run_rules_check(
    inputs: rules::PreparedRulesCheck<'_>,
    dependency_graph: Option<&no_mistakes::codebase::dependencies::graph::DepGraph>,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<CheckTask<Vec<RuleFinding>>> {
    run_rules_stage(
        rules::GraphStage::All,
        inputs,
        dependency_graph,
        sources,
        defer_suppression,
    )
}

pub(crate) fn run_rules_stage(
    stage: rules::GraphStage,
    inputs: rules::PreparedRulesCheck<'_>,
    dependency_graph: Option<&no_mistakes::codebase::dependencies::graph::DepGraph>,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<CheckTask<Vec<RuleFinding>>> {
    let (result, duration) = no_mistakes::diagnostics::measure_if_enabled(
        "analysis.rules",
        no_mistakes::diagnostics::TimingKind::Parallel,
        || inputs.run_stage(dependency_graph, sources, defer_suppression, stage),
    );
    let (output, warning) = rules_output(result);
    // A skipped Go file can hide a transaction even when other files are clean.
    let analysis_warnings = output
        .findings
        .iter()
        .chain(&output.advisories)
        .filter(|finding| {
            finding.rule == "queue-no-enqueue-in-transaction"
                && finding.target.as_deref() == Some("unanalyzable")
                && finding.file.ends_with(".go")
        })
        .map(|finding| format!("{}: {}", finding.file, finding.message))
        .collect();
    Ok(CheckTask {
        findings: output.findings,
        pre_suppressed: output.suppressed,
        react_suppression_targets: Vec::new(),
        suppression_sources: output.suppression_sources,
        advisories: output.advisories,
        analysis_warnings,
        warning,
        duration,
    })
}

fn rules_output(result: Result<PreparedRuleFindings>) -> (PreparedRuleFindings, Option<String>) {
    match result {
        Ok(output) => (output, None),
        Err(err) => (
            PreparedRuleFindings::default(),
            Some(format!("warning: rules check skipped: {err:#}")),
        ),
    }
}

pub fn run_integration_check(
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    root: &std::path::Path,
    enabled: bool,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    tsconfig_catalog: &std::sync::Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    visible_paths: &no_mistakes::codebase::ts_source::VisiblePathSnapshot,
) -> Result<CheckTask<Vec<IntegrationFinding>>> {
    let (findings, duration) = no_mistakes::diagnostics::measure_if_enabled(
        "analysis.integration",
        no_mistakes::diagnostics::TimingKind::Parallel,
        || {
            if enabled {
                integration_tests::check_with_prepared_facts_catalog_and_session(
                    root,
                    config,
                    facts,
                    std::sync::Arc::clone(tsconfig_catalog),
                    visible_paths,
                    session,
                )
            } else {
                Ok(Vec::new())
            }
        },
    );
    let findings = findings?;
    Ok(CheckTask {
        findings,
        pre_suppressed: Vec::new(),
        react_suppression_targets: Vec::new(),
        suppression_sources: Vec::new(),
        advisories: Vec::new(),
        analysis_warnings: Vec::new(),
        warning: None,
        duration,
    })
}

pub struct CodebaseCheckInputs<'a> {
    pub session: &'a no_mistakes::codebase::analysis_session::AnalysisSession,
    pub root: &'a std::path::Path,
    pub config: &'a no_mistakes::codebase::config::Config,
    pub prepared_tsconfig_catalog:
        &'a std::sync::Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    pub enabled: bool,
    pub facts: &'a CheckFactMap,
    pub inferred_roots: &'a no_mistakes::codebase::config::InferredRoots,
    pub defer_suppression: bool,
}

pub fn run_codebase_check_with_catalog(
    inputs: CodebaseCheckInputs<'_>,
) -> Result<CheckTask<Vec<PreparedUniqueExportFinding>>> {
    let CodebaseCheckInputs {
        session,
        root,
        config,
        prepared_tsconfig_catalog,
        enabled,
        facts,
        inferred_roots,
        defer_suppression,
    } = inputs;
    let (findings, duration) = no_mistakes::diagnostics::measure_if_enabled(
        "analysis.codebase",
        no_mistakes::diagnostics::TimingKind::Parallel,
        || -> Result<_> {
            Ok(if enabled {
                unique_exports::analyze_project_with_prepared_facts_catalog_and_inferred_and_session_for_check(
                    root,
                    config,
                    prepared_tsconfig_catalog,
                    facts,
                    inferred_roots,
                    session,
                    defer_suppression,
                )?
            } else {
                Vec::new()
            })
        },
    );
    let findings = findings?;
    Ok(CheckTask {
        findings,
        pre_suppressed: Vec::new(),
        react_suppression_targets: Vec::new(),
        suppression_sources: Vec::new(),
        advisories: Vec::new(),
        analysis_warnings: Vec::new(),
        warning: None,
        duration,
    })
}

#[cfg(feature = "test-support")]
pub use filesystem::{run_partial, run_topology};
