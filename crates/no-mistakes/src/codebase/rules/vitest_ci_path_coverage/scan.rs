use super::{projects::coverage_units_with_catalog, Options, RULE_ID};
use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::rules::rule_set::CiPathCoverageRequest;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[derive(Default)]
#[doc(hidden)]
pub struct ScanReport {
    pub findings: Vec<RuleFinding>,
    pub unanalyzable: Vec<RuleFinding>,
}

#[doc(hidden)]
pub struct ScanInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub rule: &'a RuleDef,
    pub opts: &'a Options,
    pub files: &'a [PathBuf],
    pub all_files: &'a [PathBuf],
    pub snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub catalog: Option<&'a super::super::PreparedVitestProjectCatalog>,
    pub sources: &'a crate::codebase::ts_source::SourceStore,
    pub workflows: Option<&'a ParsedWorkflowSet>,
}

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, all_files);
    check_with_files_from_snapshot_and_catalog(root, config, all_files, &snapshot, None)
}

pub(crate) fn check_with_files_from_snapshot_and_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    catalog: Option<&super::super::PreparedVitestProjectCatalog>,
) -> Result<Vec<RuleFinding>> {
    let sources = snapshot.source_store_for(root);
    check_with_files_from_snapshot_catalog_and_sources(
        root, config, all_files, snapshot, catalog, &sources,
    )
}

pub(crate) fn check_with_files_from_snapshot_catalog_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    catalog: Option<&super::super::PreparedVitestProjectCatalog>,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_from_snapshot_catalog_sources_and_workflows(
        root, config, all_files, snapshot, catalog, sources, None,
    )
}

#[doc(hidden)]
pub fn check_with_files_from_snapshot_catalog_sources_and_workflows(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    catalog: Option<&super::super::PreparedVitestProjectCatalog>,
    sources: &crate::codebase::ts_source::SourceStore,
    workflows: Option<&ParsedWorkflowSet>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_from_snapshot_catalog_sources_and_workflows(
        root, config, all_files, snapshot, catalog, sources, workflows, true,
    )
    .map(|diagnostics| diagnostics.findings)
}

#[expect(
    clippy::too_many_arguments,
    reason = "matches prepared snapshot, catalog, sources, and workflows signature"
)]
pub fn diagnostics_with_files_from_snapshot_catalog_sources_and_workflows(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    catalog: Option<&super::super::PreparedVitestProjectCatalog>,
    sources: &crate::codebase::ts_source::SourceStore,
    workflows: Option<&ParsedWorkflowSet>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let batches: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let policy = config.effective_rule_analysis(rule)?.unanalyzable;
            let opts: Options = rule.try_rule_options()?;
            let roots = super::super::target_roots(root, config, rule);
            let skip = super::super::skip_dir_set(config);
            let files: Vec<_> = all_files
                .iter()
                .filter(|p| super::super::file_allowed_by_roots_and_skip(root, &skip, p, &roots))
                .cloned()
                .collect();
            let files = super::super::path_filter::filter_rule_files(root, config, rule, &files)?;
            let mut report = scan(ScanInputs {
                root,
                config,
                rule,
                opts: &opts,
                files: &files,
                all_files,
                snapshot,
                catalog,
                sources,
                workflows,
            })?;
            if !defer_suppression {
                for list in [&mut report.findings, &mut report.unanalyzable] {
                    super::super::suppress_rule_findings_with_sources(root, list, sources);
                }
            }
            let mut diagnostics = AnalysisDiagnostics {
                findings: report.findings,
                ..Default::default()
            };
            for finding in report.unanalyzable {
                diagnostics.unanalyzable(policy, finding);
            }
            Ok(diagnostics)
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for batch in batches? {
        diagnostics.append(batch);
    }
    super::super::sort_findings(&mut diagnostics.findings);
    super::super::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

#[doc(hidden)]
pub fn scan(inputs: ScanInputs<'_>) -> Result<ScanReport> {
    let ScanInputs {
        root,
        config,
        rule,
        opts,
        files,
        all_files,
        snapshot,
        catalog,
        sources,
        workflows,
    } = inputs;
    if files.is_empty() && all_files.is_empty() {
        return Ok(ScanReport::default());
    }
    let loaded;
    let workflows = match workflows {
        Some(workflows) => workflows,
        None => {
            loaded = ParsedWorkflowSet::load_from_snapshot_and_sources(
                root, &config.ci, snapshot, sources,
            );
            &loaded
        }
    };
    let units = coverage_units_with_catalog(root, config, opts, catalog)?;
    // Reads the config source, so only when there is no workflow to report on.
    let resolve_unfiltered = || {
        let anchor = ConfigAnchor::resolve(root, config, Some(sources), rule);
        (anchor.file().to_string(), anchor.option_line("projectFilters"))
    };
    let outcome = (super::super::rule_set::testing()
        .vitest_ci_path_coverage
        .evaluate)(CiPathCoverageRequest {
        root,
        opts,
        files,
        all_files,
        workflows,
        sources,
        units: &units,
        unfiltered: &resolve_unfiltered,
    })?;
    Ok(ScanReport {
        findings: outcome.findings,
        unanalyzable: outcome.unanalyzable,
    })
}
