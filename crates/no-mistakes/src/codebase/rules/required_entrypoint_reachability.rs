use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan};
use crate::codebase::rules::rule_set;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "required-entrypoint-reachability";

#[doc(hidden)]
pub fn runtime_edge_kinds() -> HashSet<EdgeKind> {
    [
        EdgeKind::Import,
        EdgeKind::DynamicImport,
        EdgeKind::Require,
        EdgeKind::WorkspaceImport,
        EdgeKind::AssetImport,
    ]
    .into_iter()
    .collect()
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| {
        let allowed = runtime_edge_kinds();
        GraphBuildPlan::from_allowed(Some(&allowed))
    })
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (rule_set::graph_policy().required_entrypoint_reachability_validate)(rule)
}

pub(crate) fn check_with_graph_and_inferred(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    graph: &DepGraph,
    inferred_roots: Option<&InferredRoots>,
    sources: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    (rule_set::graph_policy().required_entrypoint_reachability_check)(
        root,
        config,
        files,
        graph,
        inferred_roots,
        sources,
    )
}
