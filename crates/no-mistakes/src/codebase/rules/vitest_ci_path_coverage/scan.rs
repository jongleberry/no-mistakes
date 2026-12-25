use super::{projects::coverage_units_with_catalog, Options, RULE_ID};
use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::vitest_ci_path_coverage::{
    ci_filters_from_parsed_with_sources, evaluate_units,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ScanReport {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) unanalyzable: Vec<RuleFinding>,
}

pub(super) struct ScanInputs<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) rule: &'a RuleDef,
    pub(super) opts: &'a Options,
    pub(super) files: &'a [PathBuf],
    pub(super) all_files: &'a [PathBuf],
    pub(super) snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub(super) catalog: Option<&'a super::super::PreparedVitestProjectCatalog>,
    pub(super) sources: &'a crate::codebase::ts_source::SourceStore,
    pub(super) workflows: Option<&'a ParsedWorkflowSet>,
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

pub(crate) fn check_with_files_from_snapshot_catalog_sources_and_workflows(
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

pub(super) fn scan(inputs: ScanInputs<'_>) -> Result<ScanReport> {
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
    let (filters, mut findings) =
        ci_filters_from_parsed_with_sources(root, &opts.workflows, workflows, sources);
    let units = coverage_units_with_catalog(root, config, opts, catalog)?;
    // Reads the config source, so only when there is no workflow to report on.
    let anchor = if filters.is_empty() {
        ConfigAnchor::resolve(root, config, Some(sources), rule)
    } else {
        ConfigAnchor::fallback()
    };
    let unfiltered = (anchor.file(), anchor.option_line("projectFilters"));
    let unit_diag = evaluate_units(root, opts, files, all_files, &filters, unfiltered, &units)?;
    findings.extend(unit_diag.findings);
    Ok(ScanReport {
        findings,
        unanalyzable: unit_diag.unanalyzable,
    })
}
