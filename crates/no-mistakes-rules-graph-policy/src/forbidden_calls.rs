//! Binding-aware call policy projected from the prepared canonical graph.

mod arguments;
pub(crate) mod config;
mod findings;
mod policy;
mod selection;
mod text;

pub const RULE_ID: &str = no_mistakes_core::codebase::rules::call_policy::FORBIDDEN_CALLS_RULE_ID;

#[doc(hidden)]
pub use no_mistakes_core::codebase::rules::call_policy::prepare_root_catalogs;
pub use no_mistakes_core::codebase::rules::call_policy::{
    configure_argument_facts, playwright_roots_configured, vitest_roots_configured,
    ArgumentFactScope,
};
pub use selection::{check_with_graph, graph_plan};

pub fn validate_rule(rule: &no_mistakes_core::config::v2::schema::RuleDef) -> anyhow::Result<()> {
    config::validate(&rule.strict_rule_options()?).map(drop)
}

#[cfg(test)]
mod tests;

/// Compatibility probe for callers that only need to know whether any
/// forbidden-calls application requests argument facts. Prepared runners use
/// [`configure_argument_facts`] to retain each application's file scope.
/// Retained for public Rust API compatibility; its only internal callers are tests.
pub fn argument_facts_required(config: &no_mistakes_core::config::v2::NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).iter().any(|application| {
        no_mistakes_core::codebase::rules::call_policy::requires_arguments(application)
    })
}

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
