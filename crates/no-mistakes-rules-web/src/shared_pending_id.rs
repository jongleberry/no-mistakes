//! Checks React lists that guard row mutations with a single shared pending ID.

mod analyze;
mod extract;
mod facts;
mod link;
mod report;
#[cfg(test)]
mod tests;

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

crate::react_rule_driver::react_rule_entry! {
    extensions: &["js", "jsx", "ts", "tsx"],
    dedup: true,
    build_link: |facts, graph, root, _session, selected| {
        Link::new(facts, graph, root, selected)
    },
}
