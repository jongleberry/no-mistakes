use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan(case: &str, args: &[&str]) -> Value {
    let root = fixture(case);
    let mut cmd = vec![
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    cmd.extend_from_slice(args);
    let output = run(&cmd);
    assert!(output.status.success(), "{args:?} {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn changed_playwright_direct_owner_requires_proven_storage() {
    for (file, owner) in [
        ("feather/state.json", "feather/e2e/robin.spec.ts"),
        ("feather/common.json", "feather/e2e/seed.spec.ts"),
    ] {
        let report = plan(
            "lark-projects",
            &["playwright", "--direct-test-owner", "--changed-file", file],
        );
        let tests = report["selected_tests"].as_array().unwrap();
        // The opaque spread in wren could override common.json.
        assert_eq!(tests.len(), 1, "{report}");
        assert_eq!(tests[0]["test_file"], owner, "{report}");
        assert_eq!(tests[0]["reasons"][0]["via"], json!(["resource"]));
    }
}

#[test]
fn changed_playwright_storage_entrypoint_distinguishes_a_whole_file_from_a_symbol() {
    let report = plan("kestrel-storage", &["--entrypoint", "meadow/root.json"]);
    let tests = report["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{report}");
    assert_eq!(tests[0]["test_file"], "meadow/e2e/root.spec.ts");
    assert_eq!(tests[0]["confidence"], "low");
    assert_eq!(
        tests[0]["reasons"][0]["via"],
        json!(["playwright-storage-state"])
    );
    let symbol = plan(
        "kestrel-storage",
        &["--entrypoint", "meadow/root.json#unused", "--symbols"],
    );
    assert_eq!(symbol["selected_tests"], json!([]), "{symbol}");
}

#[test]
fn changed_playwright_directory_targets_respect_scope() {
    for file in ["ridge.json", "ridge/playwright.config.ts"] {
        for (environment, glob, selected) in [
            ("includeRidge", "**/*.spec.ts", true),
            ("excludeRidge", "**/*.spec.ts", false),
            ("includeMeadow", "**/*.spec.ts", false),
            ("includeRidge", "meadow/**", false),
        ] {
            let report = plan(
                "kestrel-storage",
                &[
                    "playwright",
                    "--changed-file",
                    file,
                    "--config",
                    "ridge-filtered.yml",
                    "--environment",
                    environment,
                    "--include-glob",
                    glob,
                ],
            );
            let tests = report["selected_tests"].as_array().unwrap();
            assert_eq!(
                tests.len(),
                usize::from(selected),
                "{file} {environment} {glob} {report}"
            );
            if selected {
                assert_eq!(tests[0]["test_file"], "ridge/e2e/ridge.spec.ts");
                assert_eq!(tests[0]["targets"][0]["project"], "ridge");
            }
        }
    }
}
