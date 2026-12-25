use no_mistakes::codebase::test_discovery::dotnet_failure_could_own;
use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn plan_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/tests-impact-rendering")
        .join(name)
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn tests_why_preserves_vitest_setup_provenance_from_plan_json() {
    let plan_file = plan_path("why-vitest-setup.json");

    let output = run(&[
        "tests",
        "why",
        "a.test.mts",
        "--plan",
        plan_file.to_str().unwrap(),
        "--format",
        "json",
    ]);

    assert!(output.status.success());
    let why: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        why["setup/helpers.mts"][1]["detail"]["type"],
        "vitest-setup"
    );
    assert_eq!(why["setup/helpers.mts"][1]["detail"]["field"], "setupFiles");
    assert!(why["setup/helpers.mts"][0]["detail"].is_null());
}

#[test]
fn tests_comment_formats_markdown() {
    let plan_file = plan_path("comment-markdown.json");

    let output = run(&["tests", "comment", plan_file.to_str().unwrap()]);

    assert!(output.status.success());
    let markdown = stdout(&output);
    assert!(markdown.contains("# 🧪 Test Impact Analysis"));
    assert!(markdown.contains("a.test.mts"));
    assert!(markdown.contains("🟢 High"));
}

#[test]
fn tests_graph_mermaid_outputs_flowchart() {
    let plan_file = plan_path("graph-mermaid.json");

    let output_mermaid = run(&[
        "tests",
        "graph",
        plan_file.to_str().unwrap(),
        "--format",
        "mermaid",
    ]);
    assert!(output_mermaid.status.success());
    let mermaid = stdout(&output_mermaid);
    assert!(mermaid.contains("graph TD"));
    assert!(mermaid.contains("classDef changed"));
    assert!(mermaid.contains("classDef test"));
    assert!(mermaid.contains("c.mts"));
    assert!(mermaid.contains("a.test.mts"));
    assert!(mermaid.contains("vitest-setup (setupFiles)"));

    let output_json = run(&[
        "tests",
        "graph",
        plan_file.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output_json.status.success());
    let graph: serde_json::Value = serde_json::from_str(&stdout(&output_json)).unwrap();
    assert!(graph["nodes"].as_array().unwrap().len() >= 4);
    let edges = graph["edges"].as_array().unwrap();
    assert!(edges.iter().any(|edge| edge["via"] == "Import"));
    assert!(edges.iter().any(|edge| {
        edge["via"] == "vitest-setup"
            && edge["detail"]["type"] == "vitest-setup"
            && edge["detail"]["field"] == "setupFiles"
    }));
}

// `tests why` with .NET projects that fail to load: only a test one of them
// could own is affected.
const FAILED: &str = "cannot explain the test because configured .NET project(s) failed to load";

/// Tests no .NET project can own, with the changed file and the exact output.
const UNAFFECTED: &[(&str, &str, &str)] = &[
    (
        "web/foo.test.ts",
        "web/bar.ts",
        "No path found connecting changed files to test target `web/foo.test.ts`.\n",
    ),
    (
        "web/bar.test.ts",
        "web/bar.ts",
        "Path from `web/bar.ts` to `web/bar.test.ts`:\n  `web/bar.ts` ➔ [dependency] ➔ `web/bar.test.ts`\n\n",
    ),
    (
        "crates/ledger/tests/balance.rs",
        "crates/ledger/src/lib.rs",
        "No path found connecting changed files to test target `crates/ledger/tests/balance.rs`.\n",
    ),
];

/// C# tests, a test under a failed project's folder, and a compile item of a
/// project whose import failed.
const COULD_BE_OWNED: &[&str] = &[
    "broken/Tests/BrokenTests.cs",
    "healthy/Tests/HealthyTests.cs",
    "broken/widget.test.ts",
    "linked/widget.test.ts",
    "shared/linked.test.ts",
];

fn dotnet_mixed_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-mixed-why")
}

fn why(test: &str, changed: &str, plan: Option<&str>) -> Output {
    let root = dotnet_mixed_root();
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .env("PATH", "")
        .args(["tests", "why", test, "--changed", changed, "--root"])
        .arg(&root);
    if let Some(plan) = plan {
        command.arg("--plan").arg(root.join("plans").join(plan));
    }
    command.output().unwrap()
}

#[test]
fn tests_why_ignores_dotnet_failures_for_tests_no_project_could_own() {
    for plan in [None, Some("live.json"), Some("fixed-import.json")] {
        for (test, changed, stdout) in UNAFFECTED {
            // The hand-reduced plan keeps the live plan's paths.
            let output = why(test, changed, plan);
            assert_eq!(output.status.code(), Some(0), "{test} {plan:?} {output:?}");
            assert_eq!(String::from_utf8_lossy(&output.stdout), *stdout, "{plan:?}");
            assert_eq!(
                String::from_utf8_lossy(&output.stderr),
                "",
                "{test} {plan:?}"
            );
        }
    }
}

#[test]
fn tests_why_fails_for_tests_a_failed_dotnet_project_could_own() {
    for plan in [None, Some("live.json")] {
        for test in COULD_BE_OWNED {
            let output = why(test, "web/bar.ts", plan);
            assert_eq!(output.status.code(), Some(2), "{test} {plan:?} {output:?}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(FAILED), "{test} {plan:?} {stderr}");
        }
    }
}

#[test]
fn tests_why_treats_a_since_fixed_import_as_any_configured_project() {
    let output = why(
        "healthy/widget.test.ts",
        "web/bar.ts",
        Some("fixed-import.json"),
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("healthy/Directory.Build.props"), "{stderr}");
}

#[test]
fn only_a_project_that_could_own_the_test_is_affected() {
    let could_own = |test: &str| {
        dotnet_failure_could_own(&dotnet_mixed_root(), None, test, &["broken/Broken.csproj"])
            .unwrap()
    };
    assert!(could_own("broken/widget.test.ts"));
    assert!(!could_own("web/foo.test.ts"));
}

#[test]
fn tests_why_keeps_the_cargo_fallback_reason_before_the_dotnet_one() {
    let output = why("broken/tests/balance.rs", "web/bar.ts", Some("cargo-fallback.json"));
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            "unresolved Cargo manifest change; .NET project(s) failed to load: broken/Broken.csproj:"
        ),
        "{stdout}"
    );
}
