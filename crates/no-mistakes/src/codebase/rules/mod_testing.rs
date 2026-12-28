pub mod coverage_producer_assertion_owner;
pub mod integration_test_no_mocks;
pub mod no_test_git_sha;
pub mod production_exports_test_only;
pub mod require_test_per_subdir;
pub mod test_correspondence;
pub mod test_email_domain_policy;
pub mod test_fixture_size_cap;
pub mod test_no_dependency_pins;
#[doc(hidden)]
pub mod test_no_duplicate_bodies;
pub mod test_no_live_repository_scan;
#[doc(hidden)]
pub mod test_no_skips;
pub mod test_no_unmocked_dynamic_imports;
#[doc(hidden)]
pub mod test_reliability;
pub mod vitest_default_excludes;
pub mod vitest_project_mapping;
pub mod vitest_project_policy;
pub mod vitest_test_correspondence;

/// The primary and standalone pipelines request the same test import facts.
#[doc(hidden)]
pub fn test_import_files(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[std::path::PathBuf],
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let mut selected = integration_test_no_mocks::required_files(root, config, files)?;
    for rule in config.rule_applications(VITEST_PROJECT_MAPPING) {
        let opts: vitest_project_mapping::Options = rule.try_rule_options()?;
        let candidate = no_mistakes_testing_engine::vitest_project_mapping::test_candidate(&opts);
        let paths = selected_files::selected_rule_files(root, config, rule, files)?;
        selected.extend(paths.into_iter().filter(|file| {
            crate::codebase::dependencies::extract::is_indexable(file)
                && candidate(&crate::codebase::ts_source::relative_slash_path(root, file))
        }));
    }
    selected.sort();
    selected.dedup();
    Ok(selected)
}
