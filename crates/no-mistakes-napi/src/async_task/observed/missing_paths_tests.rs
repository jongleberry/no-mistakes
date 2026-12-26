//! The Node API answers a missing path like the CLI does. The CLI side is in
//! `crates/no-mistakes-cli/tests/cli_missing_paths.rs`.

use super::execute_json;
use napi::bindgen_prelude::Buffer;
use no_mistakes::test_support::materialize_missing_paths_fixture;
use serde_json::{json, Value};

type Api = fn(Value) -> napi::Result<String>;

/// Runs `api` like the task of every JSON binding does.
fn call(api: Api, options: Value) -> Result<Value, String> {
    let options = Buffer::from(options.to_string().into_bytes());
    match execute_json(&options, api, false) {
        Ok(output) => Ok(serde_json::from_slice(output.as_ref()).unwrap()),
        Err(error) => Err(error.reason.to_string()),
    }
}

const FILE_QUERIES: [Api; 4] = [
    crate::dependents_json_impl,
    crate::dependencies_json_impl,
    crate::related_json_impl,
    crate::import_usages_json_impl,
];

#[test]
fn queries_reject_only_files_that_never_existed() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    for api in FILE_QUERIES {
        for file in ["src/new.ts", "src/staged.ts", "src/unstaged.ts"] {
            call(api, json!({ "root": root, "files": [file] })).unwrap();
        }
        let error = call(api, json!({ "root": root, "files": ["scr/b.ts"] })).unwrap_err();
        assert_eq!(error, "not a file: scr/b.ts");
    }
    for path in [
        "scripts/deplyo.sh",
        "src/icno.svg",
        "scr/App.vue",
        "Acme.Web/Scv.cs",
    ] {
        let error = call(
            crate::dependents_json_impl,
            json!({ "root": root, "files": [path] }),
        )
        .unwrap_err();
        assert_eq!(error, format!("not a file: {path}"));
    }
    call(
        crate::dependents_json_impl,
        json!({ "root": root, "files": ["Acme.Web/Svc.cs"] }),
    )
    .unwrap();
    let flow = |target| {
        call(
            crate::flow_json_impl,
            json!({ "root": root, "target": target }),
        )
    };
    flow("src/staged.ts").unwrap();
    assert_eq!(flow("scr/b.ts").unwrap_err(), "not a file: scr/b.ts");
}

#[test]
fn queries_reject_an_export_that_the_file_does_not_have() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    let expected = "src/b.ts exports no `nope`";
    for target in [
        json!("src/b.ts#nope"),
        json!({ "file": "src/b.ts", "symbol": "nope" }),
    ] {
        let options = json!({ "root": root, "files": [target] });
        let error = call(crate::dependents_json_impl, options).unwrap_err();
        assert_eq!(error, expected);
    }
    let options = json!({ "root": root, "target": "src/b.ts#nope" });
    let error = call(crate::flow_json_impl, options).unwrap_err();
    assert_eq!(error, expected);
    for (target, expected_file) in [
        ("src/b.ts#Props", "src/removed_type.ts"),
        ("src/b.ts#old", "src/removed_helper.ts"),
    ] {
        let out = call(
            crate::dependents_json_impl,
            json!({ "root": root, "files": [target] }),
        )
        .unwrap();
        assert!(out["files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|f| f["path"] == expected_file)));
    }
    for target in ["src/auth.cjs#reset", "src/client.cjs#create"] {
        let out = call(
            crate::dependents_json_impl,
            json!({ "root": root, "files": [target] }),
        )
        .unwrap();
        assert_eq!(out["files"], json!([]));
    }
}

#[test]
fn a_batch_rejects_the_same_inputs_as_the_single_calls() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    let batch = |report: Value| {
        let options = json!({ "root": root, "reports": [report] });
        call(crate::analyze_project::analyze_project_value_impl, options)
    };
    for report in ["dependents", "dependencies", "importUsages"] {
        batch(json!({ "type": report, "files": ["src/staged.ts"] })).unwrap();
        let error = batch(json!({ "type": report, "files": ["scr/b.ts"] })).unwrap_err();
        assert!(error.contains("not a file: scr/b.ts"), "{report}: {error}");
    }
    // An imported package needs the graph, which this query does not build itself.
    for relationships in [json!([]), json!(["import"])] {
        let options = json!({ "files": ["charts/line.js"], "relationships": relationships });
        let mut single = options.clone();
        single["root"] = json!(root);
        call(crate::dependencies_json_impl, single).unwrap();
        let mut report = options;
        report["type"] = json!("dependencies");
        batch(report).unwrap();
    }
    let error = batch(json!({ "type": "flow", "target": "src/b.ts#nope" })).unwrap_err();
    assert!(error.contains("src/b.ts exports no `nope`"), "{error}");

    let missing = root.join("no-such-dir");
    let error = batch(json!({ "type": "check", "root": missing })).unwrap_err();
    assert!(error.contains("invalid root: root directory does not exist: "));
}

#[test]
fn a_changed_file_that_never_existed_is_a_warning() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    let known = ["src/b.ts", "src/new.ts", "src/staged.ts", "src/unstaged.ts"];
    for (api, field, name) in [
        (crate::ci_impact_json_impl as Api, "files", "path"),
        (crate::impacted_checks_json_impl, "changedFiles", "file"),
        (crate::tests_plan_json_impl, "changedFiles", "file"),
    ] {
        let warnings = |files: &[&str]| {
            let report = call(api, json!({ "root": root, field: files })).unwrap();
            report["warnings"].as_array().unwrap().clone()
        };
        assert_eq!(warnings(&known), Vec::<Value>::new(), "{field}");
        let unknown = warnings(&["src/b.ts", "scr/b.ts"]);
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert_eq!(unknown[0][name], "scr/b.ts");
    }
}

#[test]
fn every_call_rejects_a_root_that_is_not_a_directory() {
    let fixture = materialize_missing_paths_fixture();
    for (name, reason) in [
        ("no-such-dir", "root directory does not exist"),
        ("package.json", "root is not a directory"),
    ] {
        let root = fixture.path().join(name);
        for api in [
            crate::check_json_impl as Api,
            crate::dependents_json_impl,
            crate::server_routes_json_impl,
        ] {
            assert_eq!(
                call(api, json!({ "root": root, "files": ["src/b.ts"] })).unwrap_err(),
                format!("invalid root: {reason}: {}", root.display())
            );
        }
    }
}
