mod projects;
mod scan;

pub use no_mistakes_rules_testing::vitest_ci_path_coverage::{
    CoverageSource, CoverageUnit, Options, WorkflowSelector, RULE_ID,
};
pub use scan::check_with_files;
pub use scan::diagnostics_with_files_from_snapshot_catalog_sources_and_workflows;
pub(crate) use scan::check_with_files_from_snapshot_catalog_sources_and_workflows;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
