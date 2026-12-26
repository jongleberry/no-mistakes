use no_mistakes_rule_kernel::{
    file_diagnostics::AnalysisDiagnostics,
    finding::{sort_findings, RuleFinding},
};
use std::path::{Path, PathBuf};

pub mod config;
pub mod delegate;
pub mod extract;
pub mod mappings;
pub mod options;
pub mod routes;
pub mod scan;
pub mod static_values;
pub mod tracked;
pub mod words;

pub const RULE_ID: &str = "nextjs-redirect-destinations";

pub trait AliasResolver: Sync {
    fn resolve_alias(&self, specifier: &str, from: &Path) -> Option<Option<PathBuf>>;
}

pub fn missing_tracked_inventory(root: &Path) -> anyhow::Error {
    anyhow::anyhow!(
        "nextjs-redirect-destinations trackedRoutesOnly requires a prepared Git index inventory for {}. The rule fails closed because filesystem pages cannot prove Git index membership. Run against a Git-backed configured project, supply an authoritative tracked list through Rust run_filesystem_rules_with_files(), or set trackedRoutesOnly: false to use filesystem routes.",
        root.display()
    )
}

pub fn finish_findings(mut diagnostics: AnalysisDiagnostics) -> Vec<RuleFinding> {
    sort_findings(&mut diagnostics.findings);
    diagnostics.findings
}

pub fn finish_advisories(mut diagnostics: AnalysisDiagnostics) -> Vec<RuleFinding> {
    sort_findings(&mut diagnostics.advisories);
    diagnostics.advisories
}

#[cfg(test)]
mod mappings_tests;
#[cfg(test)]
mod tests;
