use anyhow::Result;
use no_mistakes_core::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
use no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources;
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
pub use no_mistakes_playwright::nextjs_redirect_destinations::{options, scan, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod dispatch;

pub fn validate_options(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<options::Options>().map(drop)
}

pub fn advisories_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    resolver: &PreparedConfigResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    let diagnostics = dispatch::collect(
        root,
        config,
        all_files,
        sources,
        None,
        dispatch::CollectPolicy {
            require_tracked_snapshot: false,
            defer_suppression: true,
        },
        resolver,
    )?;
    Ok(dispatch::finish_advisories(diagnostics))
}

pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
    resolver: &PreparedConfigResolver<'_>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = dispatch::collect(
        root,
        config,
        all_files,
        sources,
        snapshot,
        dispatch::CollectPolicy {
            require_tracked_snapshot: true,
            defer_suppression,
        },
        resolver,
    )?;
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    Ok(diagnostics)
}

pub fn finish_findings(diagnostics: AnalysisDiagnostics) -> Vec<RuleFinding> {
    dispatch::finish_findings(diagnostics)
}

#[cfg(test)]
pub(crate) use no_mistakes_core::codebase::rules::nextjs_redirect_destinations::{
    advisories_with_files, advisories_with_files_and_sources, check, check_with_files,
    check_with_files_and_sources, check_with_files_sources_and_snapshot,
    diagnostics_with_files_and_sources,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reexport_tests;
