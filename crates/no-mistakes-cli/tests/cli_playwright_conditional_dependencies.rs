// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn setup_plan(config: &str) -> Value {
    let root = fixture("tern-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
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
