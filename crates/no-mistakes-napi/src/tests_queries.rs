use super::queries::{
    call_sites_json_impl, dead_exports_json_impl, exports_of_json_impl, importers_json_impl,
    resolve_check_json_impl, string_literals::string_literals_json_impl,
};
use serde_json::Value;

#[test]
fn importers_json_lists_direct_importers() {
    let options = json!({ "file": "util.ts", "root": fixture_root("queries") }).to_string();
    let output = importers_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["dependentsCount"], 3);
}

#[test]
fn exports_of_json_skips_importers_when_requested() {
    let options = json!({
        "file": "util.ts",
        "root": fixture_root("queries"),
        "noImporters": true,
    })
    .to_string();
    let output = exports_of_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["exports"][0]["importers"], json!([]));
}

#[test]
fn dead_exports_rejects_an_unknown_name() {
    let options =
        json!({"root": fixture_root("queries"), "file": "util.ts", "names": ["used", "removed"]});
    let error = dead_exports_json_impl(crate::options::test_json_arg(options)).unwrap_err();
    assert_eq!(error.reason, "util.ts exports no `removed`");
}

#[test]
fn dead_exports_json_flags_dead() {
    let options = json!({ "file": "util.ts", "root": fixture_root("queries") }).to_string();
    let output = dead_exports_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["anyDead"], true);
}

#[test]
fn call_sites_json_reports_sites() {
    let options = json!({
        "file": "util.ts",
        "exportName": "used",
        "root": fixture_root("queries"),
    })
    .to_string();
    let output = call_sites_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["callSites"].as_array().unwrap().len(), 4);
    assert_eq!(value["partial"], false);
    assert_eq!(value["incompleteFiles"], json!([]));
}

#[test]
fn resolve_check_json_reports_unresolved() {
    let options = json!({ "file": "broken.ts", "root": fixture_root("queries") }).to_string();
    let output = resolve_check_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["allResolve"], false);
}

#[test]
fn resolve_check_json_files_uses_batch_schema() {
    let options = json!({
        "files": ["consumer.ts"],
        "root": fixture_root("queries"),
    })
    .to_string();
    let output = resolve_check_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["allResolve"], true);
    assert_eq!(value["results"][0]["file"], "consumer.ts");
    assert!(value.get("imports").is_none());
}

#[test]
fn resolve_check_json_files_rejects_empty_paths() {
    let error = resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "files": [""] }).to_string(),
    ))
    .unwrap_err();
    assert!(error
        .reason
        .contains("files must not contain an empty path"));
}

#[test]
fn resolve_check_json_files_rejects_an_empty_list_with_an_agent_friendly_error() {
    let error = resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "files": [] }).to_string(),
    ))
    .unwrap_err();
    assert_eq!(error.reason, "files must contain at least one path");
}

#[test]
fn pass4b_query_cli_and_napi_reports_share_gitignore_visibility() {
    let fixture = no_mistakes::test_support::materialize_gitignore_fixture("pass4b-shadow");
    no_mistakes::test_support::git_init(fixture.path());
    no_mistakes::test_support::git_add_all(fixture.path());
    let root = no_mistakes::codebase::ts_resolver::normalize_path(fixture.path());
    let root_string = root.display().to_string();

    let cli_exports = no_mistakes::codebase::queries::exports_of::run_json(
        no_mistakes::codebase::queries::ExportsOfArgs {
            file: PathBuf::from("query/source.ts"),
            no_importers: true,
            root: Some(root.clone()),
            tsconfig: None,
            format: Some(no_mistakes::cli::Format::Json),
            json: true,
        },
    )
    .unwrap();
    let napi_exports = exports_of_json_impl(crate::options::test_json_arg(
        json!({
            "file": "query/source.ts",
            "noImporters": true,
            "root": root_string,
        })
        .to_string(),
    ))
    .unwrap();
    let cli_exports: serde_json::Value = serde_json::from_str(&cli_exports).unwrap();
    let napi_exports: serde_json::Value = serde_json::from_str(&napi_exports).unwrap();
    assert_eq!(napi_exports, cli_exports);
    assert!(napi_exports["exports"]
        .as_array()
        .unwrap()
        .iter()
        .all(|export| export["resolved"] == "query/target.ts"));

    let cli_resolve = no_mistakes::codebase::queries::resolve_check::run_json(
        no_mistakes::codebase::queries::ResolveCheckArgs {
            files: vec![PathBuf::from("query/source.ts")],
            root: Some(root),
            tsconfig: None,
            format: Some(no_mistakes::cli::CompactJsonFormat::Json),
            json: true,
        },
    )
    .unwrap();
    let napi_resolve = resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "file": "query/source.ts", "root": root_string }).to_string(),
    ))
    .unwrap();
    let cli_resolve: serde_json::Value = serde_json::from_str(&cli_resolve).unwrap();
    let napi_resolve: serde_json::Value = serde_json::from_str(&napi_resolve).unwrap();
    assert_eq!(napi_resolve, cli_resolve);
    assert_eq!(napi_resolve["allResolve"], true);
    assert!(napi_resolve["imports"]
        .as_array()
        .unwrap()
        .iter()
        .all(|import| import["resolved"] == "query/target.ts"));
}

#[test]
fn query_impls_require_inputs() {
    let missing_file =
        importers_json_impl(crate::options::test_json_arg(json!({}).to_string())).unwrap_err();
    assert!(missing_file.reason.contains("file is required"));

    let missing_export = call_sites_json_impl(crate::options::test_json_arg(
        json!({ "file": "util.ts" }).to_string(),
    ))
    .unwrap_err();
    assert!(missing_export.reason.contains("exportName is required"));

    let resolve_ambiguous = resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "file": "consumer.ts", "files": ["consumer.ts"] }).to_string(),
    ))
    .unwrap_err();
    assert!(resolve_ambiguous
        .reason
        .contains("exactly one of file or files is required"));
}

#[test]
fn reverse_collection_diagnostics_match_cli_and_napi() {
    use no_mistakes::codebase::queries::*;
    let root = PathBuf::from(fixture_root("queries-incomplete"));
    let options = json!({ "file": "target.ts", "root": root });
    let cli = [
        importers::run_json(ImportersArgs {
            file: "target.ts".into(),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap(),
        exports_of::run_json(ExportsOfArgs {
            file: "target.ts".into(),
            no_importers: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap(),
        dead_exports::run_json(DeadExportsArgs {
            file: "target.ts".into(),
            names: vec![],
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap(),
        call_sites::run_json(CallSitesArgs {
            file: "target.ts".into(),
            export_name: "unknown".into(),
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap(),
    ];
    let bindings = [
        importers_json_impl,
        exports_of_json_impl,
        dead_exports_json_impl,
        call_sites_json_impl,
    ];
    for (index, (cli, binding)) in cli.into_iter().zip(bindings).enumerate() {
        let mut options = options.clone();
        if index == 3 {
            options["exportName"] = json!("unknown");
        }
        let cli: serde_json::Value = serde_json::from_str(&cli).unwrap();
        let napi: serde_json::Value = serde_json::from_str(
            &binding(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        assert_eq!(napi, cli);
        assert_eq!(napi["partial"], true);
        assert_eq!(napi["incompleteFiles"][0]["file"], "broken.ts");
        assert_eq!(napi["incompleteFiles"][1]["file"], "unrelated.ts");
    }
    let no_scan = exports_of_json_impl(crate::options::test_json_arg(
        json!({"file": "target.ts", "root": root, "noImporters": true}).to_string(),
    ))
    .unwrap();
    let no_scan: serde_json::Value = serde_json::from_str(&no_scan).unwrap();
    assert!(no_scan.get("partial").is_none());
    assert!(no_scan.get("incompleteFiles").is_none());
}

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
