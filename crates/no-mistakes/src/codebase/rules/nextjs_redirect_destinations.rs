use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_playwright::nextjs_redirect_destinations::{options, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod prepared;
#[doc(hidden)]
pub mod prepared_manifest_inputs;
#[doc(hidden)]
pub use prepared::with_standalone as with_standalone_resolver;
pub(crate) use prepared::with_visible_snapshot;
#[doc(hidden)]
pub use prepared::PreparedConfigResolver;

/// Rules that borrow [`PreparedConfigResolver::project_imports`].
pub(crate) fn needs_project_imports(config: &NoMistakesConfig) -> bool {
    config.rule_configured(RULE_ID)
        || config.rule_configured(super::PRODUCTION_DEPENDENCY_DECLARATIONS)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let snapshot = VisiblePathSnapshot::new(root);
    let files = crate::codebase::ts_source::discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        &snapshot.paths_for(root),
    );
    let sources = snapshot.source_store_for(root);
    check_with_files_sources_and_snapshot(root, config, &files, &sources, Some(&snapshot))
}

pub fn advisories_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    advisories_with_files_and_sources(root, config, all_files, &sources)
}

pub fn advisories_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    advisories_with_files_sources_and_deferred_suppression(root, config, all_files, sources).map(
        |mut advisories| {
            super::suppress_rule_findings_with_sources(root, &mut advisories, sources);
            advisories
        },
    )
}

#[doc(hidden)]
pub fn advisories_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    prepared::with_standalone(root, config, all_files, sources, |resolver| {
        (super::rule_set::web().nextjs_redirect_advisories_prepared)(
            root, config, all_files, sources, resolver,
        )
    })
}

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

#[doc(hidden)]
pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_sources_and_snapshot(root, config, all_files, sources, None)
}

#[doc(hidden)]
pub fn check_with_files_sources_and_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    prepared::with_standalone(root, config, all_files, sources, |resolver| {
        let diagnostics =
            diagnostics_prepared(root, config, all_files, sources, snapshot, resolver, false)?;
        Ok((super::rule_set::web().nextjs_redirect_finish_findings)(
            diagnostics,
        ))
    })
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    prepared::with_standalone(root, config, files, sources, |resolver| {
        diagnostics_prepared(
            root,
            config,
            files,
            sources,
            snapshot,
            resolver,
            defer_suppression,
        )
    })
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
    resolver: &PreparedConfigResolver<'_>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::web().nextjs_redirect_diagnostics_prepared)(
        root,
        config,
        all_files,
        sources,
        snapshot,
        resolver,
        defer_suppression,
    )
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
    resolver: &PreparedConfigResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    let diagnostics =
        diagnostics_prepared(root, config, all_files, sources, snapshot, resolver, true)?;
    Ok((super::rule_set::web().nextjs_redirect_finish_findings)(
        diagnostics,
    ))
}

/// Configured Next.js project roots admitted to the ordinary project catalog.
#[doc(hidden)]
pub fn configured_project_roots(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    let mut roots = config
        .rule_applications(RULE_ID)
        .into_iter()
        .flat_map(|rule| super::target_roots(root, config, rule))
        .collect::<Vec<_>>();
    roots.sort();
    roots.dedup();
    roots
}
