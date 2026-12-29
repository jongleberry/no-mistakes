//! Graph and policy rule implementations registered directly above `no-mistakes-core`.

pub(crate) mod call_site_allow;
pub mod entrypoint_effect_barrier;
pub mod no_single_enqueue_in_loop;
pub mod query_reached_per_item;
pub mod required_entrypoint_reachability;
pub mod unconstructed_error_class;

use no_mistakes_core::codebase::rules::rule_set::GraphPolicyRules;

/// Registered graph and policy rule table wired by the `no-mistakes` facade.
pub static RULES: GraphPolicyRules = GraphPolicyRules {
    query_reached_per_item_validate: query_reached_per_item::validate_rule,
    query_reached_per_item_check: query_reached_per_item::check_with_graph_and_session,
    entrypoint_effect_barrier_validate: entrypoint_effect_barrier::validate_rule,
    entrypoint_effect_barrier_check: entrypoint_effect_barrier::check_with_graph_and_session,
    no_single_enqueue_validate: no_single_enqueue_in_loop::validate_rule,
    no_single_enqueue_demands_analysis: no_single_enqueue_in_loop::demands_analysis,
    no_single_enqueue_graph_plan: no_single_enqueue_in_loop::graph_plan,
    no_single_enqueue_check: no_single_enqueue_in_loop::check_with_catalog,
    unconstructed_error_class_validate: unconstructed_error_class::validate_rule,
    unconstructed_error_class_check: unconstructed_error_class::check_with_graph,
    required_entrypoint_reachability_validate: required_entrypoint_reachability::validate_rule,
    required_entrypoint_reachability_check:
        required_entrypoint_reachability::check_with_graph_and_inferred,
};

#[cfg(test)]
pub(crate) mod tests;
