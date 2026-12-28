pub(crate) use no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::{
    PreparedDynamicFindings, PreparedFactsGraphRequest, RULE_ID,
};
pub(crate) use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::{ast, manual_mocks};

mod checker;
mod config;
mod reachable;
mod runtime;
mod setup_helper_graph;
mod standalone;
mod with_facts;

use no_mistakes_core::codebase::rules::rule_set::TestNoUnmockedDynamicImportsRule;
use no_mistakes_core::codebase::rules::RuleFinding;
#[cfg(test)]
use no_mistakes_core::config::v2::NoMistakesConfig;
pub(crate) use runtime::runtime_deps;
pub(crate) use standalone::{matching_test_files_with_filter, remap_resolved_path};
#[cfg(test)]
pub(super) use with_facts::check_standalone as check;
#[cfg(test)]
pub(super) use with_facts::{check_with_facts, check_with_prepared_facts};

pub(crate) static RULE: TestNoUnmockedDynamicImportsRule = TestNoUnmockedDynamicImportsRule {
    check_standalone: with_facts::check_standalone,
    check_with_facts: with_facts::check_with_facts,
    check_with_prepared_facts: with_facts::check_with_prepared_facts,
    check_prepared_graph: with_facts::check_with_prepared_facts_graph_and_session_with_suppression,
};

#[cfg(test)]
mod tests;
