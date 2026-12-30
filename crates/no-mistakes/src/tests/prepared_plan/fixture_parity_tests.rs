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
    let plan = |full: bool| {
        let mut request = PreparedTestPlanRequest::prepare(&args).unwrap();
        if full {
            // Deletions force full expansion. The sentinel cannot match the launch,
            // and is removed before planning so both queries have identical inputs.
            request.collected.deleted.push(root.join("unused.txt"));
            request.graph().unwrap();
            request.collected.deleted.clear();
        }
        generate_plan_with_prepared(&args, &request, None).unwrap()
    };
    let full = plan(true);
    assert_eq!(full.selected_tests.len(), 1);
    assert_eq!(full.selected_tests[0].test_file, expected);
    assert_eq!(full.selected_tests[0].reasons[0].via, via);
    assert_eq!(
        serde_json::to_value(plan(false)).unwrap(),
        serde_json::to_value(full).unwrap()
    );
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
