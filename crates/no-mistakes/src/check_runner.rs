pub mod enabled;
mod fact_collection;
pub mod finite_set_plan;
pub mod graph_plan;
pub(crate) mod parse_sites;
pub mod prepared;
pub mod results;
pub(crate) mod run_all;

pub use no_mistakes::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts};
pub use results::{empty_results, json_value, skills, CheckResults};
pub use run_all::{run_all_with_evidence, run_all_with_options, AnalysisOptions};
pub use run_all::{run_all_with_sql_verdicts, write_baseline, write_baseline_allow_growth};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "check_runner/coverage_effort/tests.rs"]
mod coverage_effort;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "check_runner/unique_html_ids_effort/tests.rs"]
mod unique_html_ids_effort;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "check_runner/unique_test_ids_effort/tests.rs"]
mod unique_test_ids_effort;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod mutable_registry_low_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod unbounded_effort_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "check_runner/payload_compatibility_effort/tests.rs"]
mod payload_compatibility_effort;
