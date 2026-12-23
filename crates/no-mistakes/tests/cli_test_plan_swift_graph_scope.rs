// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;
use std::process::Command;

use crate::common::stdout;

fn fixture_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/swift-plan-graph-scope")
}

fn run_plan_verbose(args: &[&str]) -> (serde_json::Value, String) {
    let root = fixture_root();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    cmd.args(args)
        .args(["--root", root.to_str().unwrap(), "--verbose-timings"]);
    let output = cmd.output().expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = serde_json::from_str(&stdout(&output)).expect("valid JSON output");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (json, stderr)
}

fn work_counter(stderr: &str, name: &str) -> Option<u64> {
    let prefix = format!("[work] {name}: ");
    stderr
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .and_then(|value| value.parse().ok())
}

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn swift_plan_skips_dotnet_and_bounds_edges_for_swift_only_changes() {
    let (test_plan, test_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--changed-file",
        "swift-packages/app/Tests/AppTests/ViewModelTests.swift",
        "--format",
        "json",
    ]);
    assert_eq!(test_plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&test_plan),
        vec!["swift-packages/app/Tests/AppTests/ViewModelTests.swift"]
    );
    // The route scan extracts the fixture's two .cs files and evaluates its
    // project even when narrowing: the scan is what proves no C# route can
    // carry the plan back into Swift. A test-file input is a leaf — nothing
    // imports a test — and no expansion seed is added where no route source
    // exists, so the narrowed graph stays empty.
    assert_eq!(work_counter(&test_err, "dotnet_frontends.file_extractions"), Some(2));
    assert_eq!(work_counter(&test_err, "graph.edges"), Some(0));

    let (core_plan, core_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--changed-file",
        "swift-packages/core/Sources/CoreModels/ModelA.swift",
        "--format",
        "json",
    ]);
    assert_eq!(core_plan["fallback_triggered"], false);
    assert_eq!(selected_files(&core_plan).len(), 6);
    assert_eq!(work_counter(&core_err, "dotnet_frontends.file_extractions"), Some(2));
    let seeded_edges = work_counter(&core_err, "graph.edges").expect("graph.edges counter");

    let (dependents_json, dep_err) = run_plan_verbose(&[
        "dependents",
        "swift-packages/core/Sources/CoreModels/ModelA.swift",
        "--relationship",
        "swift",
        "--format",
        "json",
    ]);
    let full_edges = work_counter(&dep_err, "graph.edges").expect("full graph.edges counter");
    assert_eq!(dependents_json["files"].as_array().unwrap().len(), 11);
    assert!(
        seeded_edges < full_edges,
        "expected seeded Swift plan edges ({seeded_edges}) < full graph edges ({full_edges})"
    );
}

#[test]
fn swift_plan_preserves_test_helpers_and_direct_test_owner_edges() {
    let (helper_plan, helper_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--changed-file",
        "swift-packages/app/Tests/AppTests/AppTestHelper.swift",
        "--format",
        "json",
    ]);
    assert_eq!(
        selected_files(&helper_plan),
        vec![
            "swift-packages/app/Tests/AppTests/AppTestHelper.swift",
            "swift-packages/app/Tests/AppTests/HelperConsumerTests.swift",
        ]
    );
    assert_eq!(work_counter(&helper_err, "dotnet_frontends.file_extractions"), Some(2));
    assert_eq!(work_counter(&helper_err, "graph.edges"), Some(1));

    let (direct_plan, direct_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--direct-test-owner",
        "--changed-file",
        "swift-packages/core/Sources/CoreModels/ModelA.swift",
        "--format",
        "json",
    ]);
    assert_eq!(selected_files(&direct_plan).len(), 6);
    assert_eq!(work_counter(&direct_err, "dotnet_frontends.file_extractions"), Some(2));
}

#[test]
fn swift_plan_keeps_the_whole_graph_for_a_non_swift_change() {
    let (cross_plan, cross_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--changed-file",
        "dotnet-service/Routes/Orders.cs",
        "--format",
        "json",
    ]);
    // Orders.cs serves no route in this fixture — the scan needs a route-free
    // .NET service so narrowing can engage — so nothing leads back into Swift
    // and no Swift test is selected. The C# route chain is covered end to end
    // in the swift-plan-graph-bounce-csharp fixture instead.
    assert_eq!(cross_plan["fallback_triggered"], false);
    assert!(selected_files(&cross_plan).is_empty());
    assert_eq!(work_counter(&cross_err, "dotnet_frontends.file_extractions"), Some(2));
    assert_eq!(work_counter(&cross_err, "msbuild.evaluations"), Some(1));

    let (no_http_plan, no_http_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--config",
        "no-http-client.no-mistakes.yml",
        "--changed-file",
        "dotnet-service/Routes/Orders.cs",
        "--format",
        "json",
    ]);
    assert!(selected_files(&no_http_plan).is_empty());
    assert_eq!(work_counter(&no_http_err, "dotnet_frontends.file_extractions"), Some(2));
}

#[test]
fn swift_plan_preserves_swift_server_route_cross_language_bounce_and_ts_resource_warnings() {
    for changed in [
        "swift-packages/server/Sources/ServerApi/Routes/Items.swift",
        "swift-packages/server/Sources/ServerApi/Handlers/ItemHandler.swift",
    ] {
        let (plan, err) = run_plan_verbose(&[
            "tests",
            "plan",
            "swift",
            "--config",
            "swift-route-bounce.no-mistakes.yml",
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert!(
            selected_files(&plan).is_empty(),
            "the bounce chain ran through the C# route this fixture no longer serves;              chain coverage lives in swift-plan-graph-bounce-csharp: {plan}"
        );
        assert_eq!(work_counter(&err, "dotnet_frontends.file_extractions"), Some(2));
    }

    let (ts_plan, ts_err) = run_plan_verbose(&[
        "tests",
        "plan",
        "swift",
        "--config",
        "no-http-client.no-mistakes.yml",
        "--changed-file",
        "scripts/dynamic-reader.ts",
        "--format",
        "json",
    ]);
    assert!(selected_files(&ts_plan).is_empty());
    assert_eq!(work_counter(&ts_err, "dotnet_frontends.file_extractions"), Some(2));
    assert!(
        ts_plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["file"] == "scripts/dynamic-reader.ts"),
        "expected TS resource diagnostic warning: {ts_plan}"
    );
}
