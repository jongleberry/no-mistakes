//! What stands above or between the directives of a Dart file hides none of them.
use crate::common::{fixture, run, stdout};
use serde_json::Value;

const HEADS: [&str; 8] = [
    "annotated",
    "banner",
    "between",
    "block_doc",
    "checkout",
    "functions",
    "license",
    "script",
];
const STORE: &str = "core/lib/store.dart";

fn report(args: &[&str], code: i32) -> Value {
    let root = fixture("dart-file-heads");
    let mut full = args.to_vec();
    full.extend(["--format", "json", "--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).expect("a JSON report")
}

fn strings(entries: &Value, key: &str) -> Vec<String> {
    let entries = entries.as_array().expect("a list").iter();
    let mut values: Vec<_> = entries
        .map(|entry| entry[key].as_str().unwrap().replace('\\', "/"))
        .collect();
    values.sort();
    values
}

#[test]
fn each_file_keeps_its_import() {
    for head in HEADS {
        let file = format!("app/lib/{head}.dart");
        let found = report(&["dependencies", &file, "--depth", "1"], 0);
        let files = found["files"].as_array().unwrap();
        let store = files.iter().find(|entry| entry["path"] == STORE);
        let via = &store.unwrap_or_else(|| panic!("{file}: {found}"))["via"];
        assert_eq!(
            *via,
            serde_json::json!(["dart-import", "dart-ref"]),
            "{file}"
        );
        assert_eq!(found["diagnostics"], serde_json::json!([]), "{file}");
    }
}

#[test]
fn a_plan_selects_the_test_of_each_file_without_a_warning() {
    let plan = report(&["tests", "plan", "dart", "--changed-file", STORE], 0);
    let mut expected = HEADS
        .map(|head| format!("app/test/{head}_test.dart"))
        .to_vec();
    expected.push("core/test/store_test.dart".to_string());
    assert_eq!(strings(&plan["selected_tests"], "test_file"), expected);
    assert_eq!(plan["warnings"], serde_json::json!([]));
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn a_rule_reports_the_real_violation_in_each_file() {
    let found = report(&["check"], 1);
    let mut expected = HEADS.map(|head| format!("app/lib/{head}.dart")).to_vec();
    expected.push("app/lib/between_part.dart".to_string());
    expected.sort();
    assert_eq!(strings(&found["rules"], "file"), expected);
    let targets = strings(&found["rules"], "target");
    assert!(targets.iter().all(|target| target == STORE), "{targets:?}");
}
