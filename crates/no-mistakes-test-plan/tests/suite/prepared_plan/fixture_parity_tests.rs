// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan fixture reachability under src/tests/
use super::{framework_args, TestFramework};
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::tests::plan::generate_plan_with_prepared;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{PlanArgs, TestPlan};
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

fn compare_plans(args: &PlanArgs) -> TestPlan {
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
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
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

fn runtime_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/rust-fixture-runtime")
        .canonicalize()
        .unwrap()
}

#[test]
fn linked_fixture_directory_selects_rust_reader() {
    let root = runtime_root();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.framework = None;
    args.changed_file = vec![root.join("shared/sample.txt")];
    let full = compare_plans(&args);
    assert_eq!(full.selected_tests.len(), 1, "{full:?}");
    assert_eq!(full.selected_tests[0].test_file, "tests/linked.rs");
}

#[test]
fn shared_json_keeps_vitest_barrel_initialization() {
    let root = runtime_root();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("fixtures/settings.json")];
    let plan = |full: bool| {
        let mut request = PreparedTestPlanRequest::prepare(&args).unwrap();
        let (vitest_barrel_runtime, plain_vitest_json) = request.enable_rust_test_plan_for_test();
        assert!(vitest_barrel_runtime);
        assert!(plain_vitest_json);
        if full {
            request.collected.deleted.push(root.join("unused.txt"));
        }
        let graph = request.graph().unwrap();
        let json = NodeId::file(&args.changed_file[0]);
        let reader = NodeId::file(root.join("tests/reader.rs"));
        assert!(graph
            .dependents_of_node(&json)
            .into_iter()
            .flatten()
            .any(|(node, _)| node == &reader));
        request.collected.deleted.clear();
        generate_plan_with_prepared(&args, &request, None).unwrap()
    };
    let full = plan(true);
    assert_eq!(
        full.groups[0].selected,
        ["tests/settings.test.ts", "tests/version.test.ts"]
    );
    assert_eq!(plan(false), full);
}
