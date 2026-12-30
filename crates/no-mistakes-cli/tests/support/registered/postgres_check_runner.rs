pub(crate) use no_mistakes_core::check_runner::*;

mod analysis_policy_tests;
mod annotation;
#[cfg(feature = "test-instrumentation")]
mod annotation_diagnostics_tests;
#[cfg(feature = "test-instrumentation")]
mod annotation_timings_tests;
mod append_composition_tests;
mod append_static_invalid_tests;
mod low_assignment_tests;
mod low_loop_header_tests;
mod low_reference_tests;
mod mutable_registry_low_tests;
mod parse_failure_locations_tests;
mod sql_verdict_annotation_tests;
mod sql_verdict_catalog_coverage_tests;
mod sql_verdict_conflict_pruning_tests;
mod sql_verdict_consumer_recovery_tests;
mod sql_verdict_decision_coverage_tests;
mod sql_verdict_edge_tests;
mod sql_verdict_final_gate_tests;
mod sql_verdict_helper_advisory_tests;
mod sql_verdict_matrix_tests;
mod sql_verdict_modes_tests;
mod sql_verdict_obligation_coverage_tests;
mod sql_verdict_replay_coverage_tests;
mod sql_verdict_sibling_order_tests;
mod sql_verdict_subchecks_tests;
mod sql_verdict_tests;
#[path = "postgres_check_runner/transformed_uuid_predicates/tests.rs"]
mod transformed_uuid_predicates;
mod truncated_append_parity_tests;
mod unbounded_effort_tests;
