use super::{check_with_files, RULE_ID};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::load_v2_config;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use std::os::unix::fs::symlink;
use std::path::Path;

#[test]
fn repository_coverage_patch_config_scopes_src_tests_production_files() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let config = load_v2_config(
        &repo_root,
        Some(&repo_root.join(".github/coverage-patch.yml")),
    )
    .unwrap();
    let rule = config
        .rule_applications(RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let filter = RulePathFilter::new(&repo_root, &config, rule).unwrap();

    for included in [
        "crates/no-mistakes/src/tests/mod.rs",
        "crates/no-mistakes/src/tests/plan.rs",
        "crates/no-mistakes/src/tests/impact.rs",
        "crates/no-mistakes/src/tests/graph.rs",
        "crates/no-mistakes/src/tests/plan/generate.rs",
    ] {
        assert!(
            filter.is_match(&repo_root.join(included)),
            "{included} must stay in coverage-patch scope"
        );
    }

    for excluded in [
        "crates/no-mistakes/src/tests/why_tests.rs",
        "crates/no-mistakes/src/tests/args/tests.rs",
        "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
        "crates/no-mistakes/src/tests/prepared_plan/cross_framework.rs",
        "crates/no-mistakes/src/ci/tests/foo.rs",
        "crates/no-mistakes/src/codebase/rules/coverage_patch/tests/foo.rs",
        "crates/no-mistakes-napi/src/tests/check.rs",
        "crates/no-mistakes/src/tests.rs",
    ] {
        assert!(
            !filter.is_match(&repo_root.join(excluded)),
            "{excluded} must stay outside coverage-patch scope"
        );
    }
}

#[test]
fn rejects_an_inventory_lcov_symlink_that_leaves_the_repository() {
    let saved =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/coverage-patch/fixture");
    let repository = materialize_saved_fixture(&saved.join("base"));
    let external = materialize_saved_fixture(&saved.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    let changed = root.join("src/main.ts");
    std::fs::copy(saved.join("patch/src/main.ts"), &changed).unwrap();
    let report = root.join("first.lcov");
    std::fs::remove_file(&report).unwrap();
    symlink(external.path().join("first.lcov"), &report).unwrap();

    let config = load_v2_config(root, Some(&root.join("strict.yml"))).unwrap();
    let error = check_with_files(root, &config, &[changed, report]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "coverage-patch: LCOV report first.lcov is missing or outside the repository"
    );
}
