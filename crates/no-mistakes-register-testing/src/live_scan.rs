//! Reject directory enumeration of the live repository reachable from test roots.
mod assets;
mod bun;
mod enumerators;
mod evaluate;
mod findings;
mod groups;
mod links;
mod node_loaders;
mod owned;
mod provenance;
mod reachable;
mod registry;
mod requires;
mod rust;
mod sources;
mod subprocess;

use anyhow::Result;
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::rules::call_policy::{site_source_node, SharedRoots};
use no_mistakes_core::codebase::rules::rule_set::{
    LiveScanGraphRequest, TestNoLiveRepositoryScanRule,
};
use no_mistakes_core::codebase::rules::test_no_live_repository_scan::{config, RULE_ID};
use no_mistakes_core::codebase::rules::{path_filter, target_roots};
use no_mistakes_core::perf_trace::trace;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use owned::Resolution;
use provenance::Verdict;

use config::Options;

pub(crate) static RULE: TestNoLiveRepositoryScanRule = TestNoLiveRepositoryScanRule {
    scan_rust_parsed: rust::scan_parsed,
    check_rust: rust::check_rust,
    check_native: rust::check_native,
    check_with_graph,
};

mod check;
fn check_with_graph(request: LiveScanGraphRequest<'_>) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = check::collect(request)?;
    for list in [&mut diagnostics.findings, &mut diagnostics.advisories] {
        sort_findings(list);
        list.dedup();
    }
    Ok(diagnostics)
}

#[cfg(test)]
mod tests;
