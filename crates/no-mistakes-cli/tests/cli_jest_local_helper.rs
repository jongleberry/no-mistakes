// no-mistakes-disable-file test-correspondence: CLI subprocess test for same-file Jest helper spreads
use std::path::PathBuf;
use std::process::Command;

fn run_plan(config: &str, changed_file: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-local-helper-spread");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "test",
            "plan",
            "jest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            changed_file,
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "{config}: stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON")
}

fn selected(plan: &serde_json::Value) -> Vec<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["test_file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn same_file_helper_spreads_and_wrappers_evaluate_returned_object() {
    for config in [
        "arrow.yml",
        "arrow-none.yml",
        "object.yml",
        "define-local.yml",
        "define-external.yml",
        "projects-helper.yml",
    ] {
        let plan = run_plan(config, "src/a.js");
        assert_eq!(
            selected(&plan),
            vec!["test/a.spec.js"],
            "{config}: {plan}"
        );
        assert_eq!(plan["fallback_triggered"], false, "{config}: {plan}");
    }
}

#[test]
fn unreadable_unknown_and_recursive_call_spreads_fall_back_with_warning() {
    for config in ["unreadable.yml", "unknown-call.yml", "recursive.yml"] {
        let plan = run_plan(config, "src/a.js");
        let files = selected(&plan);
        assert!(
            files.iter().any(|f| f == "src/b.test.js") && files.iter().any(|f| f == "test/a.spec.js"),
            "{config}: {plan}"
        );
        assert_eq!(plan["fallback_triggered"], true, "{config}: {plan}");
        assert!(
            !plan["warnings"].as_array().unwrap().is_empty(),
            "{config}: {plan}"
        );
    }
}
