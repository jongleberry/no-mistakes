// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn setup_plan(config: &str) -> Value {
    let root = fixture("tern-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "beach/e2e/nest.setup.ts",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn conditional_dependencies_preserve_inherited_and_explicit_file_selection() {
    let plan = setup_plan("conditional.yml");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 3, "{plan}");
    for (test, name) in tests.iter().zip(["gull", "ibis"]) {
        assert_eq!(test["test_file"], format!("beach/e2e/{name}.spec.ts"));
        assert_eq!(test["confidence"], "low");
        assert_eq!(
            test["reasons"][0]["via"],
            json!(["possible-playwright-project-dependency"])
        );
    }
    assert_eq!(tests[2]["test_file"], "beach/e2e/nest.setup.ts");
}

#[test]
fn conditional_dependencies_with_test_match_still_obscure_the_matcher() {
    let plan = setup_plan("mixed.yml");
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "test-config-fallback"
                && warning["message"].as_str().unwrap().contains("testMatch")
        }),
        "{plan}"
    );
}

#[test]
fn deleted_setups_in_distinct_directories_keep_their_own_consumers() {
    let copy = crate::saved_fixture::materialize_path(&fixture("tern-projects"));
    let root = copy.path();
    for dir in ["beach", "dune"] {
        std::fs::remove_file(root.join(dir).join("e2e/nest.setup.ts")).unwrap();
    }
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--diff",
        root.join("delete-both.diff").to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    for dir in ["beach", "dune"] {
        let gull = tests
            .iter()
            .find(|test| test["test_file"] == format!("{dir}/e2e/gull.spec.ts"))
            .unwrap();
        assert_eq!(
            gull["reasons"][0]["changed_file"],
            format!("{dir}/e2e/nest.setup.ts"),
            "{plan}"
        );
    }
}

#[test]
fn computed_dependency_follows_imported_helper() {
    check_computed_dependency(&fixture("grebe-projects"), "title.ts");
}

#[test]
fn computed_dependency_recovers_deleted_setup() {
    let copy = crate::git_tracked_rule::materialize_tracked(&fixture("grebe-projects"));
    let setup = "start/seed.spec.ts";
    std::fs::remove_file(copy.path().join(setup)).unwrap();
    check_computed_dependency(copy.path(), setup);
}

fn check_computed_dependency(root: &std::path::Path, changed: &str) {
    for mut args in [
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", changed],
        vec!["tests", "impact", changed],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            "possible.yml",
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let tests = report["selected_tests"].as_array().unwrap();
        assert!(!tests
            .iter()
            .any(|t| t["test_file"] == "shore/island.spec.ts"));
        let bay = tests
            .iter()
            .find(|t| t["test_file"] == "coast/bay.spec.ts")
            .unwrap_or_else(|| panic!("{report}"));
        assert_eq!(bay["confidence"], "low", "{report}");
        let reason = &bay["reasons"][0];
        assert_eq!(reason["changed_file"], changed);
        let possible = "possible-playwright-project-dependency";
        if changed == "title.ts" {
            assert_eq!(reason["via"], json!(["dependency", possible]));
            assert_eq!(
                reason["path"],
                json!([changed, "start/seed.spec.ts", "coast/bay.spec.ts"])
            );
        } else {
            assert_eq!(reason["via"], json!([possible]));
        }
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |warning| warning["type"] == "playwright-project-dependency-unresolved"
                        && warning["file"] == changed
                ),
            "{report}"
        );
    }
}

#[test]
fn possible_consumers_continue_across_configs_at_low_confidence() {
    let root = fixture("tern-chain");
    for args in [
        &["plan", "--full-suite-threshold=off", "--changed-file", "e2e/seed.spec.ts"][..],
        &["impact", "e2e/seed.spec.ts"],
    ] {
        let mut command = vec!["tests"];
        command.extend_from_slice(args);
        command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = run(&command);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let tests = report["selected_tests"]
            .as_array()
            .unwrap_or_else(|| panic!("{report}"));
        assert_eq!(tests.len(), 3, "{report}");
        assert_eq!(tests[1]["test_file"], "e2e/final.spec.ts");
        assert_eq!(tests[1]["confidence"], "low");
        assert_eq!(report["warnings"].as_array().unwrap().len(), 1);
        assert_eq!(
            report["warnings"][0]["type"],
            "playwright-project-dependency-unresolved"
        );
    }
}

#[test]
fn unowned_dependency_does_not_seed_project_consumers() {
    let root = fixture("tern-chain");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "helper.ts",
        "--format",
        "paths",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "unrelated.test.ts");
}

#[test]
fn shared_project_spec_connects_login_to_checkout_through_the_guest_project() {
    let root = fixture("shared-project-spec");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "login.spec.ts",
        "--format",
        "paths",
    ]);
    assert!(output.status.success(), "{output:?}");
    // Member and guest share a file, so file traversal reaches both projects.
    assert_eq!(
        stdout(&output).lines().collect::<Vec<_>>(),
        ["checkout.spec.ts", "login.spec.ts", "shared.spec.ts"]
    );
}
