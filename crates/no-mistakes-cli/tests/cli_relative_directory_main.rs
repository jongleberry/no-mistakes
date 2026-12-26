use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/relative-directory-main")
        .canonicalize()
        .unwrap()
}

fn run_json(args: &[&str]) -> (i32, Value) {
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    let output = run(&full);
    let code = output.status.code().unwrap_or(-1);
    let out = stdout(&output);
    let parsed: Value = serde_json::from_str(&out).unwrap_or_else(|err| {
        panic!(
            "invalid JSON ({err}) for args {args:?}\nstdout: {out}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    });
    (code, parsed)
}

fn file_paths(report: &Value) -> Vec<String> {
    let mut paths: Vec<String> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().replace('\\', "/"))
        .collect();
    paths.sort();
    paths
}

fn planned_tests(plan: &Value) -> Vec<String> {
    let mut tests: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().replace('\\', "/"))
        .collect();
    tests.sort();
    tests
}

#[test]
fn relative_directory_main_agrees_across_dependencies_dependents_resolve_check_and_test_plan() {
    let root = fixture_root();
    let root_s = root.to_str().unwrap();

    let (code, deps) = run_json(&[
        "dependencies",
        "--root",
        root_s,
        "--depth",
        "1",
        "--json",
        "main.ts",
    ]);
    assert_eq!(code, 0, "{deps}");
    assert_eq!(
        file_paths(&deps),
        ["folder/main.js", "lib/inner.js", "lib/main.js"]
    );

    let (code, case_deps) = run_json(&[
        "dependencies",
        "--root",
        root_s,
        "--depth",
        "1",
        "--json",
        "cases.ts",
    ]);
    assert_eq!(code, 0, "{case_deps}");
    assert_eq!(
        file_paths(&case_deps),
        [
            "broken/index.js",
            "emitted/entry.ts",
            "exports-only/index.js",
            "extless/entry.ts",
            "fallback/index.js",
            "no-recurse/index.js",
            "slashed/nested/index.js",
            "subindex/nested/index.js",
            "unchanged.ts",
            "unchanged/ignored.js",
        ]
    );

    for (target, expected_dependents) in [
        ("lib/main.js", vec!["main.test.ts", "main.ts"]),
        ("lib/inner.js", vec!["main.test.ts", "main.ts"]),
        ("folder/main.js", vec!["main.test.ts", "main.ts"]),
        ("fallback/index.js", vec!["cases.ts", "main.test.ts"]),
        ("unchanged.ts", vec!["cases.ts"]),
    ] {
        let (code, rev) = run_json(&[
            "dependents",
            "--root",
            root_s,
            "--depth",
            "1",
            "--json",
            target,
        ]);
        assert_eq!(code, 0, "{target}: {rev}");
        assert_eq!(file_paths(&rev), expected_dependents, "{target}");
    }

    for (file, expected) in [
        (
            "main.ts",
            vec![
                ("./", "lib/main.js"),
                ("./branch", "lib/inner.js"),
                ("./folder", "folder/main.js"),
            ],
        ),
        (
            "cases.ts",
            vec![
                ("./fallback", "fallback/index.js"),
                ("./broken", "broken/index.js"),
                ("./extless", "extless/entry.ts"),
                ("./emitted", "emitted/entry.ts"),
                ("./subindex", "subindex/nested/index.js"),
                ("./no-recurse", "no-recurse/index.js"),
                ("./slashed", "slashed/nested/index.js"),
                ("./unchanged", "unchanged.ts"),
                ("./unchanged/", "unchanged/ignored.js"),
                ("./exports-only", "exports-only/index.js"),
            ],
        ),
    ] {
        let (code, report) = run_json(&["resolve-check", "--root", root_s, "--json", file]);
        assert_eq!(code, 0, "{file}: {report}");
        assert_eq!(report["allResolve"], json!(true), "{file}: {report}");
        let actual: Vec<(&str, &str)> = report["imports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row["specifier"].as_str().unwrap(),
                    row["resolved"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(actual, expected, "{file}");
    }

    for target in [
        "lib/main.js",
        "lib/inner.js",
        "folder/main.js",
        "fallback/index.js",
    ] {
        let (code, plan) = run_json(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root_s,
            "--changed-file",
            target,
            "--json",
        ]);
        assert_eq!(code, 0, "{target}: {plan}");
        assert_eq!(planned_tests(&plan), ["main.test.ts"], "{target}: {plan}");
    }
}
