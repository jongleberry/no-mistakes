use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-client-barrel")
        .to_str()
        .unwrap()
        .to_string()
}

fn plan_changed(changed: &str) -> Value {
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        changed,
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
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<String> {
    let mut specs: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    specs.sort();
    specs
}

#[test]
fn unrelated_barrel_still_keeps_importers_of_the_mixed_module() {
    // `web/ui/index.ts` re-exports `Badge` and nothing imports it. Pages that
    // import another name of `my.ts` still load `categories.ts`. `other`
    // imports nothing from that module and stays out.
    let plan = plan_changed("web/http/categories.ts");
    assert_eq!(
        selected(&plan),
        [
            "e2e/category.spec.ts",
            "e2e/profile.spec.ts",
            "e2e/push.spec.ts",
        ]
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| warning["type"] != "playwright-backend-unreachable"));
}
