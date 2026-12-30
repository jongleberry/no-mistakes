// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan fixture reachability under src/tests/
use super::{framework_args, PreparedTestPlanRequest, TestFramework};
use crate::tests::plan::generate_plan_with_prepared;
use std::path::PathBuf;

fn assert_fixture_parity(changed: &str, expected: &str, via: &[&str]) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/fixture-reachability")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.framework = None;
    args.changed_file = vec![root.join(changed)];
    let full = compare_plans(&args);
    assert_eq!(full.selected_tests.len(), 1);
    assert_eq!(full.selected_tests[0].test_file, expected);
    assert_eq!(full.selected_tests[0].reasons[0].via, via);
}

fn compare_plans(args: &super::PlanArgs) -> crate::tests::TestPlan {
    let plan = |full: bool| {
        let mut request = PreparedTestPlanRequest::prepare(args).unwrap();
        if full {
            // Deletions force full expansion. The sentinel cannot match the launch,
            // and is removed before planning so both queries have identical inputs.
            request.collected.deleted.push(args.root.join("unused.txt"));
            request.graph().unwrap();
            request.collected.deleted.clear();
        }
        generate_plan_with_prepared(args, &request, None).unwrap()
    };
    let full = plan(true);
    assert_eq!(
        serde_json::to_value(plan(false)).unwrap(),
        serde_json::to_value(&full).unwrap()
    );
    full
}

#[test]
fn fixture_parity_after_launch_gap() {
    assert_fixture_parity(
        "launched.mjs",
        "alpha/tests/directory.rs",
        &["unreadable-launch", "resource"],
    );
}

#[test]
fn fixture_parity_for_matching_package_suffixes() {
    assert_fixture_parity(
        "beta/assets/fixtures/data.ts",
        "beta/tests/data.rs",
        &["resource"],
    );
}

fn assert_package_parity(changed: &str, readers: &[&str]) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/rust-fixture-importers");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "base");
    std::fs::copy(root.join(format!("{changed}.next")), root.join(changed)).unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.framework = None;
    args.base = Some("HEAD".into());
    args.changed_file = vec![root.join(changed)];
    let full = compare_plans(&args);
    let selected: Vec<_> = full
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert_eq!(selected, readers, "{full:?}");
}

#[test]
fn workspace_main_and_resolved_subpath() {
    assert_package_parity(
        "packages/fern/package.json",
        &["tests/named.rs", "tests/subpath.rs"],
    );
}

#[test]
fn directory_main() {
    assert_package_parity("local/package.json", &["tests/directory.rs"]);
}

#[test]
fn workspace_lockfile_importer() {
    assert_package_parity("package-lock.json", &["tests/named.rs"]);
}

#[test]
fn python_distribution() {
    assert_package_parity("uv.lock", &["tests/python.rs"]);
}

#[test]
fn composer_namespace() {
    assert_package_parity("composer.lock", &["tests/php.rs"]);
}

#[test]
fn unknown_package_keeps_unrelated_fixture_edges() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/rust-fixture-importers")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.framework = None;
    args.changed_file = vec![root.join("consumer.js")];
    let mut request = PreparedTestPlanRequest::prepare(&args).unwrap();
    request
        .lockfile_changed_packages
        .push(super::LockfileChangedPackage {
            package_name: "unknown-distribution".into(),
            lockfile_rel: "uv.lock".into(),
            manifest_scope: Vec::new(),
            resolution_change: super::ResolutionChange::None,
            warn_if_untraceable: true,
        });
    let sample = super::NodeId::file(root.join("assets/test-cases/python/sample.py"));
    let reader = super::NodeId::file(root.join("tests/python.rs"));
    assert!(request
        .graph()
        .unwrap()
        .dependents_of_node(&sample)
        .into_iter()
        .flatten()
        .any(|(node, _)| node == &reader));
}
