//! Graph and policy rule implementations registered directly above `no-mistakes-core`.

pub mod entrypoint_effect_barrier;
pub mod required_entrypoint_reachability;

use no_mistakes_core::codebase::rules::rule_set::GraphPolicyRules;

/// Registered graph and policy rule table wired by the `no-mistakes` facade.
pub static RULES: GraphPolicyRules = GraphPolicyRules {
    entrypoint_effect_barrier_validate: entrypoint_effect_barrier::validate_rule,
    entrypoint_effect_barrier_check: entrypoint_effect_barrier::check_with_graph_and_session,
    required_entrypoint_reachability_validate: required_entrypoint_reachability::validate_rule,
    required_entrypoint_reachability_check:
        required_entrypoint_reachability::check_with_graph_and_inferred,
};

#[cfg(test)]
pub(crate) mod tests;
