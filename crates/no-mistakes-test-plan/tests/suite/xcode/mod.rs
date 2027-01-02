use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::{Path, PathBuf};

pub(super) fn fixture_root(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

pub(super) fn plan_args(root: &Path, changed: &str) -> PlanArgs {
    PlanArgs {
        framework: Some(TestFramework::Swift),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join(changed)],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: Some(false),
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    }
}

mod bindings_tests;
mod duplicate_container_tests;
mod edge_cases_tests;
mod malformed_scheme_tests;
mod plan_extra_tests;
mod plan_guards_tests;
mod plan_no_container_tests;
mod plan_resolution_tests;
mod plan_test_filters_tests;
mod review_fixes_tests;
mod sync_and_schemes_tests;
mod test_plan_tests;
mod workspace_inferred_plan_tests;
mod workspace_packages_plan_tests;
