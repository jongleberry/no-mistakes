#[doc(hidden)]
pub mod modules;

pub(crate) use modules::module_catalog;

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::rule_set;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub const RULE_ID: &str = "no-single-enqueue-in-loop";

#[doc(hidden)]
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    (rule_set::graph_policy().no_single_enqueue_demands_analysis)(config)
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    (rule_set::graph_policy().no_single_enqueue_graph_plan)(config)
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (rule_set::graph_policy().no_single_enqueue_validate)(rule)
}

pub(crate) fn check_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    catalog: Option<modules::ModuleCatalog<'_>>,
) -> Result<Vec<RuleFinding>> {
    (rule_set::graph_policy().no_single_enqueue_check)(root, config, graph, facts, catalog)
}
