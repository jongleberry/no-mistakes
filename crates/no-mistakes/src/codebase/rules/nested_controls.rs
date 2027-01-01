//! Checks native HTML controls nested in JSX, directly or through components.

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

pub const RULE_ID: &str = "react-no-nested-buttons-and-links";

facade::react_rule_facade! {
    paths_field: nested_control_paths,
    collect_hook: nested_controls_collect_program,
    diagnostics_hook: nested_controls_diagnostics_with_graph,
    check_doc: "Check scoped JSX and TSX files for native buttons and links nested in one another.",
    graph_doc: "Imports resolve through the canonical graph, to follow shared components.",
    required_doc: "Every script file: a selected file may use a component defined outside it.",
}
