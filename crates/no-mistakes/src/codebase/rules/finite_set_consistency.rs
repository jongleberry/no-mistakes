mod effort;
mod prepared;
mod path_entries;
use effort::diagnostics_with_lookup;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_quality::finite_set_consistency::{
    Options, RULE_ID, TS_CALL_FIRST_STRING_ARGUMENT,
};
use no_mistakes_rules_quality::finite_set_consistency::extract;

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_sources_and_facts(root, config, all_files, sources, None)
}

// Legacy filesystem APIs return findings only. Check reports use the public
// diagnostics entry point below to retain non-failing advisories separately.
pub(crate) fn check_with_files_sources_and_facts(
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
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    diagnostics_with_lookup(
        root,
        config,
        all_files,
        sources,
        facts.map(|facts| facts as &dyn TsFactLookup),
        defer_suppression,
    )
}

/// TypeScript files that must have function-call facts prepared for this rule.
mod demand;
pub(crate) use demand::call_site_fact_files_from_inventory;
pub use demand::configure_sources;
pub use demand::{required_call_site_fact_files, try_required_call_site_fact_files};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "finite_set_consistency/tests/config_sets.rs"]
mod config_set_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "finite_set_consistency/tests/min_size.rs"]
mod min_size_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "finite_set_consistency/tests/path_regex.rs"]
mod path_regex_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "finite_set_consistency/low/tests.rs"]
mod low_tests;

#[cfg(test)]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod prepared_tests;
