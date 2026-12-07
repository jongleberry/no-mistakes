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
        "crates/no-mistakes/src/tests/prepared_plan/tests/cross_framework.rs",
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
fn repository_coverage_patch_config_scopes_js_package_sources() {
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
        "packages/no-mistakes/index.js",
        "packages/no-mistakes/index.mjs",
        "packages/no-mistakes/planning.js",
        "packages/no-mistakes/diagnostics.js",
        "packages/no-mistakes/scripts/stage-native.js",
        "packages/eslint-plugin-no-mistakes/src/index.js",
        "packages/no-mistakes/test-timeout-policy/plugin.mjs",
        "packages/no-mistakes/sample.cjs",
    ] {
        assert!(
            filter.is_match(&repo_root.join(included)),
            "{included} must stay in coverage-patch scope"
        );
    }

    for excluded in [
        "packages/no-mistakes/scripts/api-tests/context.js",
        "packages/eslint-plugin-no-mistakes/bench/source-proof.mjs",
        "packages/no-mistakes/test-timeout-policy/plugin.test.mjs",
        "packages/no-mistakes/scripts/api.test.js",
        "packages/no-mistakes/scripts/api.test.cjs",
        "packages/eslint-plugin-no-mistakes/test/helpers.mjs",
        "packages/no-mistakes/fixtures/sample.js",
        "packages/no-mistakes/scripts/check-policy-test-helpers.js",
        "packages/no-mistakes/scripts/fixture-relative-path.js",
        "packages/eslint-plugin-no-mistakes/vitest.config.js",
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

#[test]
fn disable_directive_audit_handles_empty_invalid_and_unresolvable_coverage_patch_scopes() {
    use crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
    use crate::codebase::rules::source_store_for_files;

    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/unchanged-scope/base");
    let repository = materialize_saved_fixture(&saved);
    let root = repository.path();
    let files = vec![
        root.join("src/changed.ts"),
        root.join("src/unchanged-directive.ts"),
    ];
    let sources = source_store_for_files(&files);

    // Not a Git repository -> diff scope fails gracefully without reading unchanged files.
    let config = load_v2_config(root, Some(&root.join("config.yml"))).unwrap();
    let prepared = PreparedDisableDirectives::prepare(root, &config, &files, &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);

    // Empty file selection -> no reads.
    let prepared = PreparedDisableDirectives::prepare(root, &config, &[], &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);

    // Disabled coverage-patch rule with invalid options -> skipped cleanly, no reads.
    let mut disabled = config.clone();
    disabled.rules[0].enabled = false;
    disabled.rules[0].options = serde_yaml::Value::Null;
    let prepared = PreparedDisableDirectives::prepare(root, &disabled, &files, &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}
