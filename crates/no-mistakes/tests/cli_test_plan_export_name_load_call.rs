use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-load-call")
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn load_time_map_keeps_the_page_that_imports_another_export() {
    // `listed` runs its callback while the module loads. The heading page
    // imports the other export and still sends `/v1/live`.
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "backend/live.ts",
        "--root",
        &root(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let mut specs: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    specs.sort();
    assert_eq!(specs, ["e2e/heading.spec.ts"]);
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| warning["type"] != "playwright-backend-unreachable"));
}
