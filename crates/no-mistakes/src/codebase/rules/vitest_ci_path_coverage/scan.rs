use super::{projects::coverage_units_with_catalog, Options, RULE_ID};
use crate::codebase::ci_graph::discover_workflow_files_from_snapshot;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::vitest_ci_path_coverage::{
    ci_filters_from_parsed_with_sources, ci_filters_from_paths, evaluate_units,
};
use std::path::{Path, PathBuf};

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
    pub(super) workflows: Option<&'a crate::codebase::ci_workflows::ParsedWorkflowSet>,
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
    workflows: Option<&crate::codebase::ci_workflows::ParsedWorkflowSet>,
) -> Result<Vec<RuleFinding>> {
    super::super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let roots = super::super::target_roots(root, config, rule);
        let skip = super::super::skip_dir_set(config);
        let files = all_files
            .iter()
            .filter(|p| super::super::file_allowed_by_roots_and_skip(root, &skip, p, &roots))
            .cloned()
            .collect::<Vec<_>>();
        let files = super::super::path_filter::filter_rule_files(root, config, rule, &files)?;
        scan(ScanInputs {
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
        })
    })
}

pub(super) fn scan(inputs: ScanInputs<'_>) -> Result<Vec<RuleFinding>> {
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
        return Ok(Vec::new());
    }
    let (filters, mut findings) = match workflows {
        Some(workflows) => {
            ci_filters_from_parsed_with_sources(root, &opts.workflows, workflows, sources)
        }
        None => ci_filters_from_paths(
            root,
            &opts.workflows,
            discover_workflow_files_from_snapshot(root, &config.ci, snapshot),
            sources,
        ),
    };
    let units = coverage_units_with_catalog(root, config, opts, catalog)?;
    // Reads the config source, so only when there is no workflow to report on.
    let anchor = if filters.is_empty() {
        ConfigAnchor::resolve(root, config, Some(sources), rule)
    } else {
        ConfigAnchor::fallback()
    };
    let unfiltered = (anchor.file(), anchor.option_line("projectFilters"));
    findings.extend(evaluate_units(
        root, opts, files, all_files, &filters, unfiltered, &units,
    )?);
    Ok(findings)
}
