//! Checks React lists that guard row mutations with a single shared pending ID.

mod analyze;
mod extract;
mod facts;
mod link;
mod report;
#[cfg(test)]
mod tests;

use crate::react_rule_driver::{finish_runs, prepare_runs, RunContext};
use anyhow::Result;
use link::Link;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use report::check_file;
use std::path::{Path, PathBuf};

pub use no_mistakes_core::codebase::rules::shared_pending_id::RULE_ID;

pub fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(extract::collect(source, program, semantic))
}

/// Entry point of the aggregate check, which holds the canonical graph.
pub fn diagnostics_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    (facts, graph): (Option<&CheckFactMap>, Option<&DepGraph>),
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let (runs, all_selected) = prepare_runs(
        RULE_ID,
        &["js", "jsx", "ts", "tsx"],
        root,
        config,
        files,
        sources,
    )?;
    let link = facts.map(|facts| Link::new(facts, graph, root, all_selected));
    let ctx = RunContext {
        rule_id: RULE_ID,
        root,
        sources,
        session,
        defer_suppression,
        dedup: true,
    };
    finish_runs(&ctx, runs, |path, msg, policy| {
        check_file(root, path, link.as_ref(), sources, msg, policy)
    })
}
