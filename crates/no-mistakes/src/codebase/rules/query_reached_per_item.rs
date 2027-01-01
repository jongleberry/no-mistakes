use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::rule_set;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressedFinding;
use std::path::Path;

#[doc(hidden)]
pub mod languages;

pub const RULE_ID: &str = "query-reached-per-item";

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

pub(crate) fn needs_recursion_facts(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|application| {
        application
            .try_rule_options::<no_mistakes_rule_kernel::effect_policy::QueryReachedPerItemOptions>(
            )
            .is_ok_and(|options| options.check_recursion)
    })
}

pub(crate) fn validate_rule(rule: &RuleDef, config: &NoMistakesConfig) -> Result<()> {
    (rule_set::graph_policy().query_reached_per_item_validate)(rule, config)
}

pub(crate) fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
    session: Option<&AnalysisSession>,
    suppressed: &mut Vec<SuppressedFinding>,
) -> Result<Vec<RuleFinding>> {
    (rule_set::graph_policy().query_reached_per_item_check)(
        root, config, graph, facts, sources, session, suppressed,
    )
}
