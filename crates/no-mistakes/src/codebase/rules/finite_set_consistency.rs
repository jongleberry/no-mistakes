use crate::codebase::dependencies::graph::TsFactLookup;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_rule_kernel::finite_set::{Options, RULE_ID, TS_CALL_FIRST_STRING_ARGUMENT};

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
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_sources_and_facts(root, config, all_files, sources, None)
}

#[doc(hidden)]
pub fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: Option<&dyn TsFactLookup>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_lookup(root, config, all_files, sources, facts, true)
        .map(|diagnostics| diagnostics.findings)
}

/// Evaluate finite sets with each application's independent effort and residual policy.
/// Returns findings and advisories; legacy filesystem Vec adapters return findings only.
#[doc(hidden)]
pub fn diagnostics_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    diagnostics_with_lookup(
        root,
        config,
        all_files,
        sources,
        facts.map(|facts| facts as &dyn TsFactLookup),
        defer_suppression,
    )
}

fn diagnostics_with_lookup(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: Option<&dyn TsFactLookup>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    (super::rule_set::quality()
        .ts_graph
        .finite_set_consistency_diagnostics)(
        root,
        config,
        all_files,
        sources,
        facts,
        defer_suppression,
    )
}

/// TypeScript files that must have function-call facts prepared for this rule.
mod demand;
#[doc(hidden)]
pub use demand::call_site_fact_files_from_inventory;
pub use demand::configure_sources;
pub use demand::{required_call_site_fact_files, try_required_call_site_fact_files};
