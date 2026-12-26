use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn report(args: &[&str]) -> Value {
    fixture_report("workspace-node-module-mode", args)
}

fn fixture_report(name: &str, args: &[&str]) -> Value {
    let root = fixture(name);
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&full);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn node_symbol_signature_impact_selects_the_emitted_caller() {
    for (entry, reader, twin) in [
        ("common.cts", "call.cts", "call.mts"),
        ("esm.mts", "call.mts", "call.cts"),
    ] {
        let report = fixture_report(
            "workspace-node-symbols",
            &[
                "symbols",
                entry,
                "--mode",
                "signature-impact",
                "--symbol",
                "bound",
            ],
        );
        let callers = report["productionCallers"].as_array().unwrap();
        assert!(callers.iter().any(|row| row["file"] == reader), "{report}");
        assert!(!callers.iter().any(|row| row["file"] == twin), "{report}");
    }
}

#[test]
fn node_symbol_reports_use_emitted_loads_for_reexports_and_redirects() {
    let query = |args: &[&str]| fixture_report("workspace-node-symbols", args);
    for (file, expected) in [("mixed.cts", "common.cts"), ("mixed.mts", "esm.mts")] {
        for options in [&[][..], &["--no-importers"][..]] {
            let report = query(&[&["exports-of", file], options].concat());
            assert_eq!(report["exports"][0]["resolved"], expected, "{report}");
        }
    }
    let report = query(&["importers", "common.cts"]);
    let readers = report["directImporters"].as_array().unwrap();
    assert!(readers.contains(&json!("connect.cts")), "{report}");
    assert!(!readers.contains(&json!("connect.mts")), "{report}");
}

#[test]
fn node_symbol_dependencies_agree_with_emitted_file_loads() {
    let query = |args: &[&str]| fixture_report("workspace-node-symbols", args);
    let rows = query(&["resolve-check", "mixed.cts"]);
    let mut targets: Vec<_> = rows["imports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["kind"].as_str().unwrap(),
                row["resolved"].as_str().unwrap(),
            )
        })
        .collect();
    targets.dedup();
    assert_eq!(
        targets,
        [
            ("static", "common.cts"),
            ("dynamic", "esm.mts"),
            ("require", "common.cts"),
        ]
    );
    let mixed = query(&["dependencies", "mixed.cts", "--symbols"]);
    let files = mixed["files"].as_array().unwrap();
    for (name, expected) in [
        ("bound", "common.cts"),
        ("relayed", "common.cts"),
        ("late", "esm.mts"),
        ("sync", "common.cts"),
    ] {
        let owners: Vec<_> = files
            .iter()
            .filter(|row| row["symbol"] == name && row["file"] != "mixed.cts")
            .map(|row| row["file"].as_str().unwrap())
            .collect();
        assert_eq!(owners, [expected], "{name}: {mixed}");
    }
    for (reader, name, expected) in [
        ("mixed.cts#relayed", "relayed", "common.cts"),
        ("mixed.cts#exposed", "bound", "common.cts"),
        ("mixed.mts#relayed", "relayed", "esm.mts"),
        ("mixed.mts#exposed", "bound", "esm.mts"),
        ("barrel.cts#late", "late", "common.cts"),
    ] {
        let report = query(&["dependencies", reader, "--symbols"]);
        assert_eq!(report["files"].as_array().unwrap().len(), 1, "{report}");
        assert_eq!(report["files"][0]["file"], expected, "{reader}");
        assert_eq!(report["files"][0]["symbol"], name, "{reader}");
    }
    let namespace = query(&["dependencies", "namespace.cts#water", "--symbols"]);
    assert_eq!(namespace["files"][0]["path"], "common.cts");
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

#[test]
fn manual_mock_loads_follow_the_operation_in_commonjs() {
    for (mock, reader) in [
        ("module/__mocks__/esm.ts", "module/dynamic.test.cts"),
        ("module/__mocks__/common.ts", "module/static.test.cts"),
    ] {
        let plan = report(&["tests", "plan", "vitest", "--changed-file", mock]);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{plan}");
        assert_eq!(tests[0]["test_file"], reader);
    }
}
