use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::process::Command;

fn query(args: &[&str]) -> Value {
    let fixture = gitignore_fixture::materialize("auto-import-declarations");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(args)
        .args(["--root", ".", "--format", "json"])
        .output()
        .unwrap();
    let warnings = String::from_utf8(output.stderr).unwrap();
    let expected = i32::from(args == ["dead-exports", HELPERS]);
    assert_eq!(output.status.code(), Some(expected), "{warnings}");
    for message in ["nuxt prepare", "missing source ../src/gone"] {
        assert_eq!(warnings.matches(message).count(), 1, "{warnings}");
    }
    assert!(warnings.contains("Results may be incomplete"), "{warnings}");
    serde_json::from_slice(&output.stdout).unwrap()
}

const HELPERS: &str = "web/src/helpers.ts";
const BADGE: &str = "web/src/MyBadge.vue";

#[test]
fn generated_names_only_count_where_unbound_and_used() {
    let report = query(&["dead-exports", HELPERS]);
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(
        report["results"],
        json!([
            {"name":"label","referenced":true,"importerCount":2},
            {"name":"unused","referenced":false,"importerCount":0},
            {"name":"format","referenced":true,"importerCount":1},
            {"name":"UnusedType","referenced":false,"importerCount":0},
            {"name":"other","referenced":true,"importerCount":1}
        ])
    );
    let report = query(&["dead-exports", BADGE]);
    assert_eq!(
        report["results"],
        json!([{"name":"default","referenced":true,"importerCount":3}])
    );
}

#[test]
fn vue_tags_and_script_reads_reach_only_the_importing_suite() {
    let report = query(&["dependents", BADGE]);
    let paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "web/src/Lazy.vue",
            "web/src/Other.vue",
            "web/src/Page.vue",
            "web/src/page.test.ts"
        ]
    );
    let plan = query(&["tests", "plan", "vitest", "--changed-file", HELPERS]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["path"],
        json!([HELPERS, BADGE, "web/src/Page.vue", "web/src/page.test.ts"])
    );
    let checks = query(&["impacted-checks", HELPERS]);
    assert_eq!(
        checks["checks"][0]["files"],
        json!(["web/src/page.test.ts"]),
        "{checks}"
    );
}
