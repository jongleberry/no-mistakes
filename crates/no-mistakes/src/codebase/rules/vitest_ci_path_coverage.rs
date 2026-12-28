mod projects;
mod scan;

pub use no_mistakes_testing_engine::ids::VITEST_CI_PATH_COVERAGE as RULE_ID;
pub use no_mistakes_testing_engine::vitest_ci_path_coverage::{
    CoverageSource, CoverageUnit, Options, WorkflowSelector,
};
pub use scan::check_with_files;
pub use scan::diagnostics_with_files_from_snapshot_catalog_sources_and_workflows;
#[doc(hidden)]
pub use scan::check_with_files_from_snapshot_catalog_sources_and_workflows;
#[doc(hidden)]
pub use scan::{scan, ScanInputs, ScanReport};
#[doc(hidden)]
pub fn check_with_files_from_snapshot_and_catalog(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
    all_files: &[std::path::PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    catalog: Option<&super::PreparedVitestProjectCatalog>,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    scan::check_with_files_from_snapshot_and_catalog(root, config, all_files, snapshot, catalog)
}
