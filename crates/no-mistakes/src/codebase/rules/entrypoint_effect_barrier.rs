use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::rule_set;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub use no_mistakes_rule_kernel::effect_policy::ENTRYPOINT_EFFECT_BARRIER_RULE_ID as RULE_ID;

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        effect_selectors: config
            .effects
            .values()
            .any(|effect| !effect.targets.is_empty()),
        ..Default::default()
    })
}

pub(crate) fn validate_rule(rule: &RuleDef, config: &NoMistakesConfig) -> Result<()> {
    (rule_set::graph_policy().entrypoint_effect_barrier_validate)(rule, config)
}

pub(crate) fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
    inferred_roots: Option<&InferredRoots>,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    (rule_set::graph_policy().entrypoint_effect_barrier_check)(
        root,
        config,
        graph,
        facts,
        sources,
        inferred_roots,
        session,
    )
}
