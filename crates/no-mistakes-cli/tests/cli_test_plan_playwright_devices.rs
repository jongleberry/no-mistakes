// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn changed_playwright_setup_keeps_possible_consumers_out_of_the_graph() {
    let root = fixture("pipit-setup");
    for (file, expected, via) in [
        (
            "reed/playwright.config.ts",
            "reed/e2e/reed.spec.ts",
            json!(["playwright-setup"]),
        ),
        (
            "birch/start.ts",
            "birch/e2e/wing.spec.ts",
            json!(["playwright-setup"]),
        ),
        (
            "birch/finish.ts",
            "birch/e2e/wing.spec.ts",
            json!(["playwright-setup"]),
        ),
        (
            "birch/label.ts",
            "birch/e2e/wing.spec.ts",
            json!(["dependency", "playwright-setup"]),
        ),
        (
            "birch/playwright.config.ts",
            "birch/e2e/wing.spec.ts",
            json!(["playwright-setup"]),
        ),
        ("elm/start.ts", "elm/e2e/wing.spec.ts", json!(["resource"])),
    ] {
        for mut args in [
            vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", file],
            vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", file],
            vec!["tests", "impact", file],
            vec!["dependents", file],
        ] {
            if file.starts_with("reed/") && args[0] == "tests" {
                args.extend(["--config", "reed.yml"]);
            }
            args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
            let output = run(&args);
            assert!(output.status.success(), "{args:?} {output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            let proven = file.starts_with("elm/");
            if args[0] == "dependents" {
                assert_eq!(
                    plan["files"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|row| row["path"] == expected),
                    proven,
                    "{args:?} {plan}"
                );
                continue;
            }
            let selected = plan["selected_tests"].as_array().unwrap();
            assert_eq!(selected.len(), 1, "{args:?} {plan}");
            assert_eq!(selected[0]["test_file"], expected, "{args:?} {plan}");
            assert_eq!(selected[0]["reasons"][0]["via"], via, "{args:?} {plan}");
            assert_eq!(
                selected[0]["confidence"],
                if proven { "high" } else { "low" },
                "{args:?} {plan}"
            );
        }
    }
}

// This spec opens an absolute URL, so it reaches the page only through the root `baseURL`.
const SPEC: &str = "e2e/cart.spec.ts";

fn report(args: &[&str]) -> Value {
    let root = fixture("playwright-device-descriptors");
    let mut full = args.to_vec();
    full.extend_from_slice(&["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn the_generated_device_projects_inherit_the_root_base_url_and_test_id_attribute() {
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/cart/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(plan["selected_tests"][0]["test_file"], SPEC, "{plan}");
    assert_eq!(plan["fallback_triggered"], false);

    let coverage = report(&["playwright", "check", "--json"]);
    assert_eq!(coverage["summary"]["uncoveredRoutes"], 0, "{coverage}");
    assert_eq!(coverage["summary"]["coveredSelectors"], 1, "{coverage}");

    let check = report(&["check", "--format", "json"]);
    assert_eq!(check["rules"], json!([]), "{check}");
}

#[test]
fn changed_playwright_storage_state_keeps_independent_paths_and_nested_owners() {
    let root = fixture("mallard-storage");
    let plan = |args: Vec<&str>| {
        let args = [
            args.as_slice(),
            &["--root", root.to_str().unwrap(), "--format", "json"],
        ]
        .concat();
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str::<Value>(&stdout(&output)).unwrap()
    };
    let scoped = plan(vec![
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "blue.json",
    ]);
    let tests = scoped["selected_tests"].as_array().unwrap();
    let targets = |file| {
        tests.iter().find(|row| row["test_file"] == file).unwrap()["targets"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(targets("e2e/shared.spec.ts"), 2, "{scoped}");
    assert_eq!(targets("e2e/plain.spec.ts"), 1);
    assert_eq!(targets("e2e/getter.spec.ts"), 1);
    let impact = plan(vec!["tests", "impact", "blue.json"]);
    let mut files = impact["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "e2e/getter.spec.ts",
            "e2e/plain.spec.ts",
            "e2e/reef/specs/fallback.spec.ts",
            "e2e/shared.spec.ts"
        ],
        "{impact}"
    );
}

fn plan(case: &str, args: &[&str]) -> Value {
    let root = fixture(case);
    let mut cmd = vec![
        "tests",
        "plan", "--full-suite-threshold=off",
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

#[test]
fn changed_playwright_storage_state_narrows_a_shared_spec() {
    let plan = plan(
        "plume-storage",
        &["playwright", "--changed-file", "auth/sunbird.json"],
    );
    let targets = plan["selected_tests"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{plan}");
    assert_eq!(targets[0]["project"], "sunbird");
}

#[test]
fn changed_playwright_storage_state_retains_directory_fallback() {
    let root = fixture("kestrel-storage");
    for mut args in [
        vec!["tests", "plan", "--changed-file", "ridge.json"],
        vec!["tests", "impact", "ridge.json"],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            "ridge.yml",
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "ridge/e2e/ridge.spec.ts",
            "{plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["reasons"][0]["via"],
            json!(["playwright-storage-state"])
        );
    }
}

#[test]
fn changed_playwright_storage_state_synthesizes_missing_directory_targets() {
    let copy = crate::saved_fixture::materialize_path(&fixture("kestrel-storage"));
    let root = copy.path();
    let diff = root.join("removed-ridge.diff");
    for input in [
        ["--changed-file", "ridge.json"],
        ["--diff", diff.to_str().unwrap()],
    ] {
        if input[0] == "--diff" {
            std::fs::remove_file(root.join("ridge.json")).unwrap();
        }
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            input[0],
            input[1],
            "--root",
            root.to_str().unwrap(),
            "--config",
            "ridge.yml",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{plan}");
        assert_eq!(tests[0]["test_file"], "ridge/e2e/ridge.spec.ts");
        assert_eq!(tests[0]["confidence"], "low");
        assert_eq!(
            tests[0]["reasons"][0]["via"],
            json!(["playwright-storage-state"])
        );
        assert_eq!(
            tests[0]["targets"][0]["config"],
            "ridge/playwright.config.ts"
        );
        assert_eq!(plan["execution_targets"][0]["project"], "ridge");
        assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");
    }
}

#[test]
fn changed_playwright_storage_state_deleted_after_an_opaque_spread() {
    let root = fixture("kestrel-storage");
    let diff = root.join("removed.diff");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/lost.spec.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["via"],
        json!(["playwright-storage-state"])
    );
}

#[test]
fn changed_playwright_storage_state_keeps_uncertain_reads_out_of_the_graph() {
    for (fixture_name, file, spec) in [
        (
            "lark-projects",
            "feather/common.json",
            "feather/e2e/wren.spec.ts",
        ),
        ("kestrel-storage", "inner.json", "e2e/inner.spec.ts"),
        ("conditional-storage", "conditional.json", "e2e/conditional.spec.ts"),
        ("kestrel-storage", "elm.json", "e2e/elm.spec.ts"),
        ("kestrel-storage", "ash.json", "e2e/ash.spec.ts"),
        (
            "mallard-storage",
            "reef.json",
            "e2e/reef/specs/fallback.spec.ts",
        ),
        ("kestrel-storage", "outer.json", "e2e/outer.spec.ts"),
        ("kestrel-storage", "merged.json", "e2e/merged.spec.ts"),
        ("kestrel-storage", "common.json", "e2e/inherit.spec.ts"),
        (
            "kestrel-storage",
            "meadow/root.json",
            "meadow/e2e/root.spec.ts",
        ),
    ] {
        let root = fixture(fixture_name);
        let output = run(&[
            "dependents",
            "--root",
            root.to_str().unwrap(),
            file,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let graph: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert!(
            !graph["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["path"] == spec),
            "{graph}"
        );
        for mut args in [
            vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", file],
            vec!["tests", "impact", file],
            vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", file],
        ] {
            args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
            let output = run(&args);
            assert!(output.status.success(), "{output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            let tests = plan["selected_tests"].as_array().unwrap();
            let row = tests
                .iter()
                .find(|row| row["test_file"] == spec)
                .unwrap_or_else(|| panic!("{args:?} {plan}"));
            assert_eq!(
                row["reasons"][0]["via"],
                json!(["playwright-storage-state"]),
                "{plan}"
            );
            assert!(!tests
                .iter()
                .any(|row| row["test_file"] == "e2e/control.spec.ts"));
            if fixture_name == "lark-projects" {
                assert_eq!(tests.len(), 2, "{plan}");
                assert!(tests
                    .iter()
                    .any(|row| row["test_file"] == "feather/e2e/seed.spec.ts"));
            }
        }
    }
}

#[test]
fn changed_playwright_storage_state_is_a_shared_resource_edge() {
    let root = fixture("lark-projects");
    for mut args in [
        vec!["tests", "plan", "--changed-file", "feather/state.json"],
        vec!["tests", "impact", "feather/state.json"],
    ] {
        args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{args:?} {plan}");
        assert_eq!(selected[0]["test_file"], "feather/e2e/robin.spec.ts");
        assert_eq!(selected[0]["reasons"][0]["via"], json!(["resource"]));
    }
}

#[test]
fn changed_playwright_storage_state_selects_only_the_consuming_project() {
    let plan = plan(
        "lark-projects",
        &["playwright", "--changed-file", "feather/state.json"],
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "feather/e2e/robin.spec.ts");
    assert_eq!(selected[0]["targets"][0]["project"], "robin");
    assert!(plan.get("unaccounted_changed_files").is_none());
    assert_eq!(plan["fallback_triggered"], true);
    assert_eq!(plan["warnings"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["warnings"][0]["type"], "playwright-storage-state-unresolved");
}

#[test]
fn changed_playwright_storage_state_preserves_root_inheritance() {
    let plan = plan(
        "lark-projects",
        &["playwright", "--changed-file", "feather/common.json"],
    );
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{plan}");
    assert_eq!(tests[0]["test_file"], "feather/e2e/seed.spec.ts");
    assert_eq!(tests[0]["confidence"], "high");
    assert_eq!(tests[1]["test_file"], "feather/e2e/wren.spec.ts");
    assert_eq!(tests[1]["confidence"], "low");
}

#[test]
fn changed_playwright_storage_state_requires_a_confirmed_match() {
    let report = plan(
        "pipit-storage",
        &["playwright", "--changed-file", "session.json"],
    );
    let tests = report["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{report}");
    assert_eq!(tests[0]["test_file"], "birch/e2e/wing.spec.ts");
    assert_eq!(tests[0]["confidence"], "low");
    assert_eq!(tests[1]["test_file"], "elm/e2e/wing.spec.ts");
    assert_eq!(tests[1]["confidence"], "high");
}
