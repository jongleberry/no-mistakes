use super::resolve_check_json_impl;
use crate::queries::string_literals::string_literals_json_impl;
use serde_json::{json, Value};
use std::path::PathBuf;

fn compact_fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/compact-json")
        .join(name)
        .display()
        .to_string()
}

fn call_compact_query(func: fn(Value) -> napi::Result<String>, input: Value) -> Value {
    let text = func(crate::options::test_json_arg(input.to_string())).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn compact_json_napi_matches_v1_contract_and_keeps_defaults() {
    let basic = compact_fixture("basic");
    let plan_dir = compact_fixture("plan-warnings");

    let std_lit = call_compact_query(
        string_literals_json_impl,
        json!({ "root": basic, "files": ["a.mjs"] }),
    );
    let cmp_lit = call_compact_query(
        string_literals_json_impl,
        json!({ "root": basic, "files": ["a.mjs"], "format": "compact-json" }),
    );
    assert!(std_lit.get("compactVersion").is_none());
    assert_eq!(cmp_lit["compactVersion"], 1);
    assert_eq!(cmp_lit["literals"][0]["items"].as_array().unwrap().len(), 3);

    let std_flow = call_compact_query(
        crate::flow_json_impl,
        json!({ "root": basic, "target": "c.mjs" }),
    );
    let cmp_flow = call_compact_query(
        crate::flow_json_impl,
        json!({ "root": basic, "target": "c.mjs", "format": "compact-json" }),
    );
    assert!(std_flow.get("compactVersion").is_none());
    assert_eq!(cmp_flow["compactVersion"], 1);
    assert!(cmp_flow["edges"][0]["from"].is_u64());

    let cmp_res = call_compact_query(
        resolve_check_json_impl,
        json!({ "root": basic, "file": "c.mjs", "format": "compact-json" }),
    );
    assert_eq!(cmp_res["compactVersion"], 1);
    assert!(cmp_res["imports"][0].get("computed").is_none());
    assert!(cmp_res.get("unresolved").is_none());

    let cmp_res_batch = call_compact_query(
        resolve_check_json_impl,
        json!({ "root": basic, "files": ["c.mjs"], "format": "compact-json" }),
    );
    assert_eq!(cmp_res_batch["compactVersion"], 1);
    assert!(cmp_res_batch.get("unresolvedFiles").is_none());
    assert!(cmp_res_batch["results"][0].get("unresolved").is_none());

    let cmp_tgt = call_compact_query(
        crate::tests_targets_json_impl,
        json!({ "root": basic, "framework": "vitest", "files": ["a.mjs", "b.mjs", "c.mjs"], "format": "compact-json" }),
    );
    assert_eq!(cmp_tgt["compactVersion"], 1);
    assert!(cmp_tgt["messages"]["unmatched-test"].is_string());

    let cmp_plan = call_compact_query(
        crate::cli_parity::tests_plan_json_impl,
        json!({ "root": plan_dir, "framework": "vitest", "changedFiles": ["dynamic.test.mjs"], "format": "compact-json" }),
    );
    assert_eq!(cmp_plan["compactVersion"], 1);
    assert!(cmp_plan["messages"]["dynamic-resource-path"].is_string());

    let batched = call_compact_query(
        crate::analyze_project::analyze_project_json_impl,
        json!({
            "root": basic,
            "reports": [
                { "type": "stringLiterals", "id": "lit", "files": ["a.mjs"], "format": "compact-json" },
                { "type": "flow", "id": "flow", "target": "c.mjs", "format": "compact-json" }
            ]
        }),
    );
    assert_eq!(batched["reports"][0]["result"]["compactVersion"], 1);
    assert_eq!(
        batched["reports"][0]["result"]["literals"][0]["items"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(batched["reports"][1]["result"]["compactVersion"], 1);
    assert!(batched["reports"][1]["result"]["edges"][0]["from"].is_u64());
}

#[test]
fn compact_plan_documents_restore_messages_for_node_renderers() {
    let mut plan = call_compact_query(
        crate::cli_parity::tests_plan_json_impl,
        json!({ "root": compact_fixture("plan-warnings"), "framework": "vitest",
            "changedFiles": ["dynamic.test.mjs"], "format": "compact-json",
            "includeComment": true, "fullSuiteThreshold": "off" }),
    );
    let expected = plan["comment"].as_str().unwrap().to_owned();
    for line in [5, 9] {
        let location = format!("(`dynamic.test.mjs:{line}`)");
        assert_eq!(expected.matches(&location).count(), 1, "{expected}");
    }
    assert!(plan["warnings"][0].get("message").is_none());
    let version = plan
        .as_object_mut()
        .unwrap()
        .remove("compactVersion")
        .unwrap();
    plan["compact_version"] = version;
    for input in [json!(plan.to_string()), plan] {
        let options = json!({"planJson": input});
        let comment = crate::tests_comment_markdown_impl(options.clone()).unwrap();
        assert_eq!(comment, expected);
        let graph = call_compact_query(crate::tests_graph_json_impl, options);
        assert!(graph["nodes"].is_array());
    }
}

#[test]
fn resolve_check_napi_matches_ambient_module_declarations() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/resolve-check-ambient-subpaths/fixture")
        .display()
        .to_string();
    let expected = json!([
        "canvas-kit/missing",
        "canvas-kit/augmented",
        "canvas-kit/aXbYc",
        "ledger-sdk/missing",
    ]);
    let single = call_compact_query(
        resolve_check_json_impl,
        json!({ "root": root, "file": "app/index.ts" }),
    );
    assert_eq!(single["allResolve"], false);
    assert_eq!(single["unresolved"], expected);

    let batch = call_compact_query(
        resolve_check_json_impl,
        json!({ "root": root, "files": ["app/index.ts"] }),
    );
    assert_eq!(batch["results"], json!([single]));

    let aggregate = call_compact_query(
        crate::analyze_project::analyze_project_json_impl,
        json!({
            "root": root,
            "reports": [
                {
                    "type": "dependencies",
                    "id": "closure",
                    "files": ["app/index.ts"],
                    "relationships": ["import-static"],
                    "projection": "paths"
                },
                { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
            ]
        }),
    );
    assert_eq!(
        aggregate["reports"][1]["result"]["results"][0], single,
        "{aggregate}"
    );

    let unreadable = call_compact_query(
        resolve_check_json_impl,
        json!({
            "root": root,
            "file": "app/index.ts",
            "tsconfig": "tsconfig.unreadable.json"
        }),
    );
    assert_eq!(unreadable["allResolve"], true);
    assert_eq!(
        unreadable["warnings"][0]["type"],
        json!("ambient-declaration-incomplete")
    );
    assert_eq!(
        unreadable["warnings"][0]["file"],
        json!("broken-types/invalid.d.ts")
    );

    let prog_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/resolve-check-ambient-program/fixture")
        .display()
        .to_string();
    let prog = call_compact_query(
        resolve_check_json_impl,
        json!({ "root": prog_root, "file": "src/index.ts" }),
    );
    assert_eq!(
        prog["unresolved"],
        json!(["canvas-kit/from-augment", "canvas-kit/missing"])
    );
    assert!(prog.get("warnings").is_none());
}
