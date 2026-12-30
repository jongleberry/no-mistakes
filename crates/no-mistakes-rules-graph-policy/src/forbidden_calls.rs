//! Binding-aware call policy projected from the prepared canonical graph.

mod arguments;
pub(crate) mod config;
mod findings;
mod policy;
mod selection;
mod text;

pub const RULE_ID: &str = no_mistakes_core::codebase::rules::call_policy::FORBIDDEN_CALLS_RULE_ID;

pub use no_mistakes_core::codebase::rules::call_policy::{
    playwright_roots_configured, vitest_roots_configured,
};
pub use no_mistakes_core::codebase::rules::forbidden_calls::argument_facts_required;
pub use selection::{check_with_graph, graph_plan};

pub fn validate_rule(rule: &no_mistakes_core::config::v2::schema::RuleDef) -> anyhow::Result<()> {
    config::validate(&rule.strict_rule_options()?).map(drop)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod argument_rule_tests;
#[cfg(test)]
mod automock_initializers_tests;
#[cfg(test)]
mod explicit_playwright_tests;
#[cfg(test)]
mod explicit_vitest_tests;
#[cfg(test)]
mod external_chains_tests;
#[cfg(test)]
mod mock_boundaries_tests;
#[cfg(test)]
mod mock_graph_tests;
#[cfg(test)]
mod parse_errors_tests;
#[cfg(test)]
mod playwright_tests;
