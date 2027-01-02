// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::run;
use serde_json::{json, Value};
use std::path::PathBuf;

fn run_json(args: &[&str]) -> Value {
    let output = run(args);
    assert!(
        output.status.success(),
        "args={args:?} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn mutated_setup_project_keeps_dependency_selection_and_silences_warning() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-missing-project/mutated-setup");
    let root_str = root.to_str().unwrap();

    let plan = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/setup.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["type"] != "playwright-project-missing"),
        "{plan}"
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    let files: Vec<&str> = selected
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec!["spec/desktop.spec.ts", "spec/setup.spec.ts"],
        "{plan}"
    );
    for entry in selected {
        assert_eq!(entry["confidence"], "high", "{entry}");
    }
    let setup_targets = selected
        .iter()
        .find(|entry| entry["test_file"] == "spec/setup.spec.ts")
        .unwrap()["targets"]
        .as_array()
        .unwrap();
    assert!(
        setup_targets
            .iter()
            .any(|target| target["project"] == "obsolete"),
        "{plan}"
    );

    let impacted = run_json(&[
        "impacted-checks",
        "--root",
        root_str,
        "--format",
        "json",
        "spec/setup.spec.ts",
    ]);
    assert_eq!(impacted["fallback_triggered"], false, "{impacted}");
    assert!(
        impacted["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["type"] != "playwright-project-missing"),
        "{impacted}"
    );
    let checks = impacted["checks"].as_array().unwrap();
    let impacted_files: Vec<&str> = checks
        .iter()
        .flat_map(|check| check["files"].as_array().unwrap())
        .map(|file| file.as_str().unwrap())
        .collect();
    assert!(impacted_files.contains(&"spec/setup.spec.ts"), "{impacted}");
    assert!(
        impacted_files.contains(&"spec/desktop.spec.ts"),
        "{impacted}"
    );
    assert!(
        !impacted_files.contains(&"spec/admin.spec.ts"),
        "{impacted}"
    );
    assert!(
        !impacted_files.contains(&"spec/other.spec.ts"),
        "{impacted}"
    );
    assert!(
        checks.iter().any(|check| check["command"]
            .as_array()
            .unwrap()
            .contains(&json!("obsolete"))),
        "{impacted}"
    );
}
