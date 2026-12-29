// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;
use std::process::Command;

use crate::common::stdout;

fn run_plan(fixture: &str, args: &[&str]) -> (serde_json::Value, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    cmd.args(args)
        .args(["--root", root.to_str().unwrap(), "--verbose-timings", "--lock-timeout", "0"]);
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

/// The dependents path leaves Swift through a static `readFileSync` of the
/// changed file in a TypeScript route and comes back through the Swift HTTP
/// client that calls the route. No Swift file serves a route, so the plan
/// still narrows.
fn changed_model_args() -> Vec<&'static str> {
    vec![
        "tests",
        "plan", "swift",
        "--full-suite-threshold=off",
        "--changed-file",
        "swift-packages/isolated/Sources/IsoLib/ModelS.swift",
        "--format",
        "json",
    ]
}

/// Test X references HTTP clients A and B, and the route only B calls reads
/// the changed file. Every expansion seed must keep its own traversal: if X
/// is reached from A first and that marks it visited for B, the X -> B edge
/// is lost and the narrowed plan selects nothing where the full graph
/// selects X.
#[test]
fn bounce_shared_parent_selects_test_referencing_both_clients() {
    let (plan, stderr) = run_plan("swift-plan-graph-bounce-shared-parent", &changed_model_args());
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan),
        vec!["swift-packages/clients/Tests/ClientsTests/XTests.swift"]
    );
    let edges = work_counter(&stderr, "graph.edges").expect("graph.edges counter");
    assert!(edges < 15, "expected narrowed edges ({edges}) below the full graph (15)");
}

/// Test T makes its own HTTP call (so it is itself an expansion seed) and
/// references client B, whose route reads the changed file. With all seeds
/// marked visited up front in one shared traversal, the T -> B edge between
/// the two seeds is never emitted and the narrowed plan selects nothing.
#[test]
fn bounce_seed_to_seed_selects_test_that_is_also_a_seed() {
    let (plan, stderr) = run_plan("swift-plan-graph-bounce-seed-to-seed", &changed_model_args());
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan),
        vec!["swift-packages/clients/Tests/ClientsTests/TTests.swift"]
    );
    let edges = work_counter(&stderr, "graph.edges").expect("graph.edges counter");
    assert!(edges < 11, "expected narrowed edges ({edges}) below the full graph (11)");
}

/// Direct inputs still narrow and select in both fixtures: the expansion
/// closure must contain the direct dependents of each client.
#[test]
fn bounce_fixtures_select_direct_client_dependents() {
    for (fixture, test_file) in [
        ("swift-plan-graph-bounce-shared-parent", "swift-packages/clients/Tests/ClientsTests/XTests.swift"),
        ("swift-plan-graph-bounce-seed-to-seed", "swift-packages/clients/Tests/ClientsTests/TTests.swift"),
    ] {
        let (plan, _stderr) = run_plan(
            fixture,
            &[
                "tests",
                "plan", "swift",
                "--full-suite-threshold=off",
                "--changed-file",
                "swift-packages/clients/Sources/Clients/ClientB.swift",
                "--format",
                "json",
            ],
        );
        assert!(
            selected_files(&plan).contains(&test_file),
            "{fixture}: {test_file} not in {:?}",
            selected_files(&plan)
        );
    }
}

/// The dependents path leaves Swift through a static `readFileSync` of the
/// changed file in a TypeScript route, crosses a C# proxy — directly and
/// through a C# helper class — and comes back through the Swift clients that
/// call the C# routes. The .cs files serve routes, so the route scan must
/// keep the whole graph: narrowing would drop the .NET facts and the Swift
/// clients' paths back to the changed file, selecting nothing where the full
/// graph selects X.
#[test]
fn bounce_csharp_proxy_keeps_the_whole_graph() {
    let (plan, stderr) = run_plan("swift-plan-graph-bounce-csharp", &changed_model_args());
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan),
        vec!["swift-packages/clients/Tests/ClientsTests/XTests.swift"]
    );
    let edges = work_counter(&stderr, "graph.edges").expect("graph.edges counter");
    let dotnet_extractions =
        work_counter(&stderr, "dotnet_frontends.file_extractions").expect("extraction counter");
    assert!(
        dotnet_extractions >= 2,
        "the route scan must extract the .cs files ({dotnet_extractions} extractions)"
    );
    // The whole graph carries the C# reference hop; a narrowed graph would
    // drop it and select nothing above.
    assert!(edges >= 10, "expected the whole graph, got {edges} edges");
}

/// The cap counts unique seeds of both kinds together. The cap fixture has
/// exactly 200 HTTP-client expansion seeds; 56 model inputs bring the total
/// to the cap (256, still narrowing) and one more input crosses it, so the
/// whole graph is kept. Neither kind alone reaches the cap: 57 inputs or 200
/// expansion seeds are each below it.
#[test]
fn seed_cap_counts_inputs_and_expansion_together() {
    let fixture = "swift-plan-graph-cap";
    let input_args = |count: usize| -> Vec<String> {
        let mut args: Vec<String> = ["tests", "plan", "swift", "--format", "json"]
            .iter()
            .map(|part| part.to_string())
            .collect();
        for index in 0..count {
            args.push("--changed-file".to_string());
            args.push(format!("swift-packages/clients/Sources/Models/Model{index:02}.swift"));
        }
        args
    };
    let run = |count: usize| -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let args = input_args(count);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        cmd.args(args.iter().map(String::as_str))
            .args(["--root", root.to_str().unwrap(), "--verbose-timings", "--lock-timeout", "0"]);
        let output = cmd.output().expect("no-mistakes should run");
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let at_cap = run(56);
    let over_cap = run(57);
    let further_over_cap = run(58);
    let at_edges = work_counter(&at_cap, "graph.edges").expect("graph.edges counter");
    let over_edges = work_counter(&over_cap, "graph.edges").expect("graph.edges counter");
    let further_edges = work_counter(&further_over_cap, "graph.edges").expect("graph.edges counter");
    assert!(
        at_edges < over_edges,
        "256 seeds should narrow ({at_edges} edges) where 257 keeps the whole graph ({over_edges} edges)"
    );
    // Only the whole graph satisfies this: past the cap every input keeps the
    // same graph, while a narrowed graph grows with each added input, so this
    // equality fails if the cap is removed or raised.
    assert_eq!(
        over_edges, further_edges,
        "257 and 258 seeds should both keep the whole graph ({over_edges} vs {further_edges} edges)"
    );
}
