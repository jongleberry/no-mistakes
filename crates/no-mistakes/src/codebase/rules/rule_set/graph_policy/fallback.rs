//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::GraphPolicyRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_validate_with_config(_: &RuleDef, _: &NoMistakesConfig) -> Result<()> {
    Ok(())
}

fn noop_entrypoint_effect_barrier(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
    _: &CheckFactMap,
    _: Option<&SourceStore>,
    _: Option<&InferredRoots>,
    _: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_required_entrypoint_reachability(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &DepGraph,
    _: Option<&InferredRoots>,
    _: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

pub(in super::super) static CORE_FALLBACK: GraphPolicyRules = GraphPolicyRules {
    entrypoint_effect_barrier_validate: noop_validate_with_config,
    entrypoint_effect_barrier_check: noop_entrypoint_effect_barrier,
    required_entrypoint_reachability_validate: noop_validate,
    required_entrypoint_reachability_check: noop_required_entrypoint_reachability,
};
