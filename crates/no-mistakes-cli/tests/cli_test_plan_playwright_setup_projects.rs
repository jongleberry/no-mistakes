// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn changed_playwright_setup_outside_output_scope_reaches_consumers() {
    let root = fixture("tern-projects");
    let consumer = "beach/e2e/ibis.spec.ts";
    for changed in ["beach/e2e/nest.setup.ts", "beach/e2e/label.ts"] {
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--include-glob",
            consumer,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{plan}");
        assert_eq!(selected[0]["test_file"], consumer);
        assert_eq!(selected[0]["confidence"], "low");
    }
}

#[test]
fn changed_playwright_setup_live_directory_fallback_reaches_dependents() {
    let root = fixture("osprey-projects");
    for changed in ["start/seed.spec.ts", "title.ts"] {
        let output = run(&[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            changed,
            "--root",
            root.to_str().unwrap(),
            "--config",
            "fallback.yml",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{plan}");
        assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
        assert_eq!(selected[0]["confidence"], "low");
    }
}

#[test]
fn changed_playwright_setup_deletion_retains_unresolved_directory_matchers() {
    for (file, diff) in [
        ("start/seed.spec.ts", "delete-seed.diff"),
        ("title.ts", "delete-title.diff"),
    ] {
        assert_fallback_deletion(file, diff);
    }
}

fn assert_fallback_deletion(file: &str, diff: &str) {
    let copy = crate::saved_fixture::materialize_path(&fixture("osprey-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join(file)).unwrap();
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--diff",
        root.join(diff).to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
        "--config",
        "fallback.yml",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
}

#[test]
fn changed_playwright_setup_uncertain_storage_reaches_leaf_with_low_confidence() {
    let root = fixture("osprey-projects");
    for mut args in [
        vec![
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "state.json",
        ],
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", "state.json"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint", "state.json"],
        vec!["tests", "impact", "state.json"],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            "empty.yml",
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        let bay = selected
            .iter()
            .find(|test| test["test_file"] == "coast/bay.spec.ts")
            .unwrap();
        assert_eq!(bay["confidence"], "low");
        if args[2] == "playwright" {
            assert_eq!(
                bay["reasons"][0]["via"],
                json!(["possible-playwright-project-dependency"])
            );
            continue;
        }
        assert_eq!(
            bay["reasons"][0]["via"],
            json!(["playwright-storage-state", "playwright-project-dependency"])
        );
    }
}

#[test]
fn changed_playwright_setup_selects_possible_directory_owners() {
    let root = fixture("avocet-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "start/seed.spec.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 2, "{plan}");
    let lagoon = selected
        .iter()
        .find(|test| test["test_file"] == "coast/lagoon.spec.ts")
        .unwrap();
    assert_eq!(lagoon["confidence"], "low");
    assert_eq!(lagoon["targets"][0]["project"], "lagoon");
    assert_eq!(
        lagoon["reasons"][0]["via"][0],
        "possible-playwright-project-dependency"
    );
    assert!(selected
        .iter()
        .any(|t| t["test_file"] == "start/seed.spec.ts"));
}

#[test]
fn changed_playwright_setup_reaches_a_leaf_through_an_empty_project() {
    let root = fixture("osprey-projects");
    for mut args in [
        vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", "title.ts"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", "start/seed.spec.ts"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint", "start/seed.spec.ts"],
        vec!["tests", "impact", "start/seed.spec.ts"],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            "empty.yml",
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        assert!(
            selected
                .iter()
                .any(|test| test["test_file"] == "coast/bay.spec.ts"),
            "{plan}"
        );
    }
}

#[test]
fn changed_playwright_setup_with_an_unresolved_name_keeps_possible_consumers() {
    let root = fixture("osprey-projects");
    let input = "start/seed.spec.ts";
    for mut args in [
        vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", input],
        vec!["tests", "impact", input],
    ] {
        args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
        assert_eq!(selected[0]["confidence"], "low");
        assert_eq!(selected[1]["test_file"], input);
    }
}

#[test]
fn changed_playwright_setup_reaches_overlapping_owners_on_edit_and_deletion() {
    let copy = crate::saved_fixture::materialize_path(&fixture("tern-projects"));
    let root = copy.path();
    let test = "dune/e2e/nest.setup.ts";
    let diff = root.join("delete-nest.diff");
    for (flag, arg) in [("--changed-file", test), ("--diff", diff.to_str().unwrap())] {
        if flag == "--diff" {
            std::fs::remove_file(root.join(test)).unwrap();
        }
        let output = run(&[
            "tests",
            "plan",
            "playwright",
            flag,
            arg,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(
            selected.len(),
            if flag == "--diff" { 1 } else { 2 },
            "{plan}"
        );
        assert!(
            selected
                .iter()
                .any(|test| test["test_file"] == "dune/e2e/gull.spec.ts"),
            "{plan}"
        );
    }
}

#[test]
fn changed_playwright_setup_helper_deletion_reaches_opaque_dependents() {
    let copy = crate::saved_fixture::materialize_path(&fixture("tern-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join("beach/e2e/label.ts")).unwrap();
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--diff",
        root.join("delete-label.diff").to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| test["test_file"] == "beach/e2e/ibis.spec.ts"),
        "{plan}"
    );
}

#[test]
fn changed_playwright_storage_and_helper_seeds_are_combined() {
    let root = fixture("siskin-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "state.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 3, "{plan}");
}

#[test]
fn changed_playwright_setup_retains_uncertain_matchers_for_tests_and_helpers() {
    let root = fixture("siskin-projects");
    for changed in ["start/seed.spec.ts", "label.ts"] {
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        let pine = &selected[0];
        assert_eq!(pine["test_file"], "grove/pine.spec.ts");
        assert_eq!(pine["confidence"], "low");
        assert_eq!(
            pine["reasons"][0]["via"],
            json!(["possible-playwright-project-dependency"])
        );
        assert_eq!(selected[1]["test_file"], "start/seed.spec.ts");
    }
}

#[test]
fn changed_playwright_setup_project_impact_distinguishes_possible_consumers() {
    let root = fixture("tern-projects");
    for mut args in [
        vec!["tests", "impact", "beach/e2e/nest.setup.ts"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", "beach/e2e/nest.setup.ts"],
    ] {
        args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        let tern = selected
            .iter()
            .find(|test| test["test_file"] == "beach/e2e/tern.spec.ts")
            .unwrap();
        assert_eq!(
            tern["reasons"][0]["via"],
            json!([
                "playwright-project-dependency",
                "playwright-project-dependency"
            ])
        );
        assert!(selected.iter().any(|test| {
            test["test_file"] == "beach/e2e/ibis.spec.ts"
                && test["confidence"] == "low"
                && test["reasons"][0]["via"] == json!(["possible-playwright-project-dependency"])
        }));
    }
}

#[test]
fn changed_playwright_setup_helper_reaches_a_project_with_an_opaque_override() {
    let root = fixture("tern-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "beach/e2e/label.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 4, "{plan}");
    assert!(selected
        .iter()
        .any(|test| test["test_file"] == "beach/e2e/ibis.spec.ts" && test["confidence"] == "low"));
}

#[test]
fn changed_playwright_setup_project_follows_chains_in_its_config_only() {
    let root = fixture("tern-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "beach/e2e/nest.setup.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let mut selected = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    selected.sort_unstable();
    assert_eq!(
        selected,
        [
            "beach/e2e/gull.spec.ts",
            "beach/e2e/ibis.spec.ts",
            "beach/e2e/nest.setup.ts",
            "beach/e2e/tern.spec.ts",
        ]
    );
}

#[test]
fn changed_playwright_setup_project_selects_its_dependents_only() {
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--config",
        "dependents.yml",
        "--changed-file",
        "feather/e2e/seed.spec.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{plan}");
    assert!(tests
        .iter()
        .any(|test| test["test_file"] == "feather/e2e/seed.spec.ts"));
    let robin = tests
        .iter()
        .find(|test| test["test_file"] == "feather/e2e/robin.spec.ts")
        .unwrap();
    assert_eq!(robin["targets"][0]["project"], "robin");
    assert_eq!(
        robin["reasons"][0]["via"],
        json!(["playwright-project-dependency"])
    );
}

#[test]
fn changed_playwright_storage_state_deletion_reaches_downstream_projects() {
    let copy = crate::git_tracked_rule::materialize_tracked(&fixture("lark-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join("feather/common.json")).unwrap();
    let diff = root.join("delete-common.diff");
    check_storage_deletion(root, "--diff", diff.to_str().unwrap());
    check_storage_deletion(root, "--changed-file", "feather/common.json");
}

fn check_storage_deletion(root: &std::path::Path, flag: &str, input: &str) {
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--config",
        "dependents.yml",
        flag,
        input,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| {
                test["test_file"] == "feather/e2e/robin.spec.ts"
                    && test["targets"][0]["project"] == "robin"
            }),
        "{plan}"
    );
}
