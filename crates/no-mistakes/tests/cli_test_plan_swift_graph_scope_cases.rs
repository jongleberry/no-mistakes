// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;
use std::process::Command;

/// Whether the plan read the .NET project, which only the whole graph does.
fn reads_dotnet(extra: &[&str]) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-plan-graph-scope");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", "swift", "--format", "json", "--verbose-timings"])
        .args(["--root", root.to_str().unwrap()])
        .args(extra)
        .output()
        .expect("no-mistakes should run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    stderr.contains("[work] dotnet_frontends.file_extractions:")
}

#[test]
fn every_swift_input_that_cannot_leave_swift_skips_the_dotnet_project() {
    for path in [
        "swift-packages/core/Sources/CoreModels/ModelA.swift",
        "swift-packages/core/Tests/CoreTests/CoreAPITests.swift",
        "swift-packages/core/Package.swift",
        "swift-packages/core/Package.resolved",
    ] {
        assert!(!reads_dotnet(&["--changed-file", path]), "{path}");
        assert!(!reads_dotnet(&["--entrypoint", path]), "entrypoint {path}");
    }
}

#[test]
fn any_other_input_keeps_the_whole_graph() {
    for path in [
        "dotnet-service/Routes/Orders.cs",
        "scripts/dynamic-reader.ts",
        // Not a manifest of a configured package.
        "swift-packages/plain/Package.swift",
        // A missing file, as a deletion is: nothing proves it was Swift input.
        "swift-packages/core/Sources/CoreModels/Removed.swift",
        // A missing path shaped like a configured package's manifest: a
        // deletion or rename of Package.resolved keeps the whole graph.
        "swift-packages/app/Package.resolved",
    ] {
        assert!(reads_dotnet(&["--changed-file", path]), "{path}");
        assert!(reads_dotnet(&["--entrypoint", path]), "entrypoint {path}");
    }
}

#[test]
fn queues_server_routes_and_change_reports_keep_the_whole_graph() {
    let swift = "swift-packages/core/Sources/CoreModels/ModelA.swift";
    for config in ["kafka.no-mistakes.yml", "swift-route-bounce.no-mistakes.yml"] {
        assert!(reads_dotnet(&["--config", config, "--changed-file", swift]), "{config}");
    }
    assert!(reads_dotnet(&["--changes", "changes.json"]));
}
