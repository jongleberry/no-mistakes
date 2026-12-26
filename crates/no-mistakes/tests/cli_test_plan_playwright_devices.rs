// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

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
        "plan",
        "playwright",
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
        "plan",
        "playwright",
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
fn changed_playwright_setup_helper_reaches_consumers_with_uncertain_matchers() {
    let root = fixture("siskin-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "label.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected
            .iter()
            .any(|test| test["test_file"] == "grove/pine.spec.ts"),
        "{plan}"
    );
    assert!(
        !selected
            .iter()
            .any(|test| test["test_file"] == "hill/fir.spec.ts"),
        "{plan}"
    );
}

#[test]
fn changed_playwright_setup_project_impact_has_only_proven_edges() {
    let root = fixture("tern-projects");
    for mut args in [
        vec!["tests", "impact", "beach/e2e/nest.setup.ts"],
        vec!["tests", "plan", "--changed-file", "beach/e2e/nest.setup.ts"],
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
        assert!(selected
            .iter()
            .all(|test| !test["test_file"].as_str().unwrap().contains("ibis")));
    }
}

#[test]
fn changed_playwright_setup_helper_reaches_a_project_with_an_opaque_override() {
    let root = fixture("tern-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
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
        "plan",
        "playwright",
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
        "plan",
        "playwright",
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
            "e2e/plain.spec.ts",
            "e2e/reef/specs/fallback.spec.ts",
            "e2e/shared.spec.ts"
        ],
        "{impact}"
    );
}

#[test]
fn changed_playwright_storage_state_narrows_a_shared_spec() {
    let root = fixture("plume-storage");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "auth/sunbird.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let targets = plan["selected_tests"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{plan}");
    assert_eq!(targets[0]["project"], "sunbird");
}

#[test]
fn changed_playwright_storage_state_has_no_edge_for_an_uncertain_override() {
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "--changed-file",
        "feather/common.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 2, "{plan}");
    assert_eq!(selected[0]["test_file"], "feather/e2e/robin.spec.ts");
    assert_eq!(
        selected[0]["reasons"][0]["via"],
        json!(["resource", "playwright-project-dependency"])
    );
    assert_eq!(selected[1]["test_file"], "feather/e2e/seed.spec.ts");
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
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "feather/state.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "feather/e2e/robin.spec.ts");
    assert_eq!(selected[0]["targets"][0]["project"], "robin");
    assert!(plan.get("unaccounted_changed_files").is_none());
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn changed_playwright_storage_state_deletion_reaches_downstream_projects() {
    let copy = crate::saved_fixture::materialize_path(&fixture("lark-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join("feather/common.json")).unwrap();
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--diff",
        root.join("delete-common.diff").to_str().unwrap(),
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

#[test]
fn changed_playwright_storage_state_preserves_root_inheritance() {
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "feather/common.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        files,
        [
            "feather/e2e/robin.spec.ts",
            "feather/e2e/seed.spec.ts",
            "feather/e2e/wren.spec.ts"
        ]
    );
}
