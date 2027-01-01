//! Checks React lists that guard row mutations with a single shared pending ID.

use super::react_rule_facade as facade;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "react-no-shared-pending-id";

facade::react_rule_facade! {
    paths_field: shared_pending_id_paths,
    collect_hook: shared_pending_id_collect_program,
    diagnostics_hook: shared_pending_id_diagnostics_with_graph,
    check_doc: "Check scoped JS/TS/JSX/TSX files for shared scalar pending IDs across row mutations.",
    graph_doc: "Imports resolve through the canonical graph, to follow custom hooks and child components.",
    required_doc: "Every script file: a selected component may import a hook or child outside `include`.",
}
