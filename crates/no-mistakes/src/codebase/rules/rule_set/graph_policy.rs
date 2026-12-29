//! Graph and policy rules registered directly above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type EntrypointEffectBarrierCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    &CheckFactMap,
    Option<&SourceStore>,
    Option<&InferredRoots>,
    Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>>;

pub type RequiredEntrypointReachabilityCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &DepGraph,
    Option<&InferredRoots>,
    Option<&SourceStore>,
) -> Result<Vec<RuleFinding>>;

pub struct GraphPolicyRules {
    pub entrypoint_effect_barrier_validate: fn(&RuleDef, &NoMistakesConfig) -> Result<()>,
    pub entrypoint_effect_barrier_check: EntrypointEffectBarrierCheck,
    pub required_entrypoint_reachability_validate: fn(&RuleDef) -> Result<()>,
    pub required_entrypoint_reachability_check: RequiredEntrypointReachabilityCheck,
}
