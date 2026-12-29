// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common;

use common::{run, stdout};
use std::path::PathBuf;

fn manifests_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-manifests"),
    )
}

fn work_counter(stderr: &str, name: &str) -> Option<u64> {
    let prefix = format!("[work] {name}: ");
    stderr.lines().find_map(|line| {
        line.strip_prefix(&prefix)
            .map(|value| value.trim().parse().expect("work counter is a u64"))
    })
}

#[test]
fn scoped_plan_parses_each_manifest_once_and_reuses_closure_resolutions() {
    let root = manifests_fixture();
    let output = run(&[
        "tests",
        "plan", "vitest",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "packages/p0/src/index.ts",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(output.status.success(), "{stderr}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();

    assert_eq!(plan["inventory"]["scope"], "projects", "{plan:#}");
    assert_eq!(plan["inventory"]["sources"]["imports"], 1, "{plan:#}");
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 6, "{plan:#}");

    // Seven package.json files: the workspace root and six packages.
    let parses = work_counter(&stderr, "manifest.parses").expect("manifest.parses");
    assert!(parses <= 7, "{parses} manifest parses:\n{stderr}");

    // The import closure classifies every import; the graph build must read
    // those answers instead of classifying the same imports again.
    let requests = work_counter(&stderr, "resolver.classification_requests");
    assert!(requests.is_some_and(|count| count > 0), "{stderr}");
    assert_eq!(
        work_counter(&stderr, "resolver.classifications"),
        None,
        "{stderr}"
    );
}
