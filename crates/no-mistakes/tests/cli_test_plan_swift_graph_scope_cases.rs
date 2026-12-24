// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;
use std::process::Command;

/// Whether the plan keeps the whole graph. Narrowed graphs in this fixture
/// carry at most a few dozen edges where the whole graph carries 146, and the
/// route scan reads the fixture's two .cs files either way, so the edge count
/// is the only signal that separates the paths.
fn keeps_whole_graph(extra: &[&str]) -> bool {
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
    let edges = stderr
        .lines()
        .find_map(|line| line.strip_prefix("[work] graph.edges: "))
        .and_then(|value| value.parse::<u64>().ok())
        .expect("graph.edges counter");
    edges >= 100
}

#[test]
fn every_swift_input_that_cannot_leave_swift_narrows_the_graph() {
    for path in [
        "swift-packages/core/Sources/CoreModels/ModelA.swift",
        "swift-packages/core/Tests/CoreTests/CoreAPITests.swift",
        "swift-packages/core/Package.swift",
        "swift-packages/core/Package.resolved",
    ] {
        assert!(!keeps_whole_graph(&["--changed-file", path]), "{path}");
        assert!(!keeps_whole_graph(&["--entrypoint", path]), "entrypoint {path}");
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
        assert!(keeps_whole_graph(&["--changed-file", path]), "{path}");
        assert!(keeps_whole_graph(&["--entrypoint", path]), "entrypoint {path}");
    }
}

#[test]
fn queues_server_routes_and_change_reports_keep_the_whole_graph() {
    let swift = "swift-packages/core/Sources/CoreModels/ModelA.swift";
    for config in ["kafka.no-mistakes.yml", "swift-route-bounce.no-mistakes.yml"] {
        assert!(keeps_whole_graph(&["--config", config, "--changed-file", swift]), "{config}");
    }
    assert!(keeps_whole_graph(&["--changes", "changes.json"]));
}
