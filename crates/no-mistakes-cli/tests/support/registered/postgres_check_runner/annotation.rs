pub(crate) use no_mistakes_core::check_runner::run_all_with_evidence;

#[cfg(feature = "test-instrumentation")]
mod annotation_demand_public_tests;
mod annotation_demand_tests;
mod annotation_excluded_roots_tests;
mod annotation_scope_work_tests;
mod annotation_shared_init_tests;
