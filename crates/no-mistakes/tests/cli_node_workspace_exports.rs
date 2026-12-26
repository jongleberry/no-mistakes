use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn report(args: &[&str]) -> Value {
    let root = fixture("workspace-node-module-mode");
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&full);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn static_imports_follow_the_emitted_module_format() {
    for (reader, target) in [
        ("reader.test.ts", "common.cjs"),
        ("reader.test.cts", "common.cjs"),
        ("reader.test.mts", "esm.mjs"),
        ("module/reader.test.ts", "module/esm.mjs"),
        ("module/reader.test.cts", "module/common.cjs"),
    ] {
        let row = &report(&["resolve-check", reader])["imports"][0];
        assert_eq!(row["kind"], "static", "{reader}");
        assert_eq!(row["resolved"], target, "{reader}");
    }

    let config = fixture("workspace-node-module-mode").join("tsconfig.json");
    let forced = report(&[
        "dependencies",
        "reader.test.ts",
        "--tsconfig",
        config.to_str().unwrap(),
    ]);
    assert_eq!(forced["files"][0]["path"], "common.cjs");
    let checked = report(&[
        "resolve-check",
        "async.test.cts",
        "--tsconfig",
        config.to_str().unwrap(),
    ]);
    assert_eq!(checked["imports"][0]["resolved"], "common.cjs");
    assert_eq!(checked["imports"][1]["resolved"], "esm.mjs");

    let mixed = report(&["dependencies", "async.test.cts"]);
    let targets: Vec<_> = mixed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["common.cjs", "esm.mjs"]);
}

#[test]
fn commonjs_changes_reach_static_readers_in_reverse_queries_and_test_plans() {
    let expected = json!(["async.test.cts", "reader.test.cts", "reader.test.ts"]);
    let importers = report(&["importers", "common.cjs"]);
    assert_eq!(importers["directImporters"], expected);
    let dead = report(&["dead-exports", "common.cjs"]);
    assert_eq!(dead["anyDead"], false);

    let plan = report(&["tests", "plan", "vitest", "--changed-file", "common.cjs"]);
    assert_eq!(plan["fallback_triggered"], false);
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| &test["test_file"])
        .collect();
    assert_eq!(json!(selected), expected);
}
