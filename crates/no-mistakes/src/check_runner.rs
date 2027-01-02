pub mod enabled;
mod fact_collection;
pub mod finite_set_plan;
pub mod graph_plan;
pub(crate) mod parse_sites;
pub mod prepared;
pub mod results;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod run_all;
#[cfg(not(any(test, feature = "test-support")))]
pub(crate) mod run_all;

pub use no_mistakes::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts};
pub use results::{empty_results, json_value, skills, CheckResults};
pub use run_all::{run_all_with_evidence, run_all_with_options, AnalysisOptions};
pub use run_all::{run_all_with_sql_verdicts, write_baseline, write_baseline_allow_growth};

pub fn has_failures(results: &CheckResults) -> bool {
    results.has_blocking_incomplete()
        || !results.react.is_empty()
        || !results.queues.is_empty()
        || !results.rules.is_empty()
        || !results.integration.is_empty()
        || !results.codebase.is_empty()
        || results.warnings.len() > results.analysis_warning_count
        || results
            .baseline_ratchet
            .as_ref()
            .is_some_and(|report| report.has_failures())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
