use super::super::analyze_project_json_impl;
use super::{static_call_property_files, AnalyzeProjectOptions};
use serde_json::{json, Value};
use std::path::PathBuf;

fn root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/static-call-properties/fixture"),
    )
}

fn query() -> Value {
    json!({
        "files": ["src/issue.ts", "src/imported.ts", "src/broken.ts", "missing.ts"],
        "callees": [{ "name": "Setting" }, { "name": "Setting", "from": "@app/settings" }],
        "properties": ["key"],
    })
}

fn standalone(mut options: Value) -> Value {
    options["root"] = json!(root());
    let output = crate::queries::static_call_properties::static_call_properties_json_impl(
        crate::options::test_json_arg(options.to_string()),
    )
    .unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn the_report_matches_the_standalone_query_alone_and_in_a_batch() {
    let expected = standalone(query());
    assert!(
        expected["calls"].as_array().unwrap().len() > 20,
        "{expected:#}"
    );
    assert_eq!(expected["partial"], true);

    let mut request = query();
    request["type"] = json!("staticCallProperties");
    // A second request with other files and names shares the pass.
    let other = json!({
        "type": "staticCallProperties",
        "files": ["src/arguments.ts"],
        "callees": [{ "name": "define" }],
        "argument": 1,
        "properties": ["key"],
    });
    let mut other_options = other.clone();
    other_options.as_object_mut().unwrap().remove("type");
    let other_expected = standalone(other_options);
    let dependencies = json!({ "type": "dependencies", "files": ["src/issue.ts"] });
    for others in [
        vec![],
        vec![dependencies.clone()],
        vec![dependencies, json!({ "type": "check" })],
        vec![json!({ "type": "stringLiterals", "files": ["src/issue.ts"] })],
    ] {
        let mut reports = vec![request.clone(), other.clone()];
        reports.extend(others.clone());
        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root(), "reports": reports }).to_string(),
        ))
        .unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(
            output["reports"][0]["result"], expected,
            "beside {others:?}"
        );
        assert_eq!(output["reports"][1]["result"], other_expected);
    }
}

#[test]
fn symbols_and_call_sites_beside_it_keep_the_extension_based_parse() {
    let report = assert_parity(json!({
        "type": "staticCallProperties",
        "callees": [{ "name": "Setting" }],
        "properties": ["key"],
    }));
    assert_eq!(report["calls"], json!([]));
}

#[test]
fn only_static_call_requests_add_their_files_to_the_fact_pass() {
    let options: AnalyzeProjectOptions = serde_json::from_value(json!({
        "root": root(),
        "reports": [
            {
                "type": "staticCallProperties",
                "files": ["src/issue.ts"],
                "callees": [{ "name": "Setting" }],
                "properties": ["key"],
            },
            { "type": "dependencies", "files": ["src/values.ts"] },
        ],
    }))
    .unwrap();

    assert_eq!(
        static_call_property_files(&options).unwrap(),
        [root().join("src/issue.ts")]
    );
}

#[test]
fn an_invalid_callee_fails_the_whole_request() {
    for (callee, message) in [
        (json!({ "name": "a=b" }), "invalid callee name"),
        (json!({ "name": "cfg.Setting" }), "invalid callee"),
        (json!({ "name": "Setting", "from": "" }), "invalid callee"),
    ] {
        let error = analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root(),
                "reports": [{
                    "type": "staticCallProperties",
                    "files": ["missing.ts"],
                    "callees": [callee],
                    "properties": ["key"],
                }]
            })
            .to_string(),
        ))
        .unwrap_err();

        assert!(error.reason.contains(message), "{error}");
    }
}

const DECLARATIONS: &str = "src/types.d.ts";
const JSX_IN_JS: &str = "src/widget.js";

fn parity_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/analyze-project-parse-parity/project"),
    )
}

/// The first report's result, or why the whole request failed.
fn analyze(reports: &[Value]) -> Result<Value, String> {
    let request = json!({ "root": parity_root(), "reports": reports }).to_string();
    let output = analyze_project_json_impl(crate::options::test_json_arg(request))
        .map_err(|error| error.reason.clone())?;
    let mut output: Value = serde_json::from_str(&output).unwrap();
    Ok(output["reports"][0]["result"].take())
}

/// `symbols` and `callSites` read a file with the historical symbols parse. A
/// query batched beside them must still answer from the extension-based parse,
/// so `query` over both files must not change beside the reports that use the
/// symbols parse.
pub(super) fn assert_parity(mut query: Value) -> Value {
    query["files"] = json!([DECLARATIONS, JSX_IN_JS]);
    let alone = analyze(std::slice::from_ref(&query)).unwrap();
    // OXC reads no JSX from `.js`, alone or in a batch; the file is reported.
    assert_eq!(alone["incompleteFiles"].as_array().unwrap().len(), 1);
    assert_eq!(alone["incompleteFiles"][0]["file"], JSX_IN_JS);
    assert_eq!(alone["incompleteFiles"][0]["reason"], "parse-error");

    let symbols = json!({ "type": "symbols", "files": [DECLARATIONS] });
    let call_sites = json!({ "type": "callSites", "file": DECLARATIONS, "exportName": "declared" });
    let dependencies = json!({ "type": "dependencies", "files": [JSX_IN_JS] });
    for others in [
        vec![symbols.clone()],
        vec![call_sites.clone()],
        vec![
            symbols,
            call_sites,
            dependencies,
            json!({ "type": "check" }),
        ],
    ] {
        let mut reports = vec![query.clone()];
        reports.extend(others.clone());
        assert_eq!(analyze(&reports).unwrap(), alone, "beside {others:?}");
    }

    // The symbols parse gives up on JSX in `.js`, which fails the whole request
    // whether or not the query is in it.
    let symbols = json!({ "type": "symbols", "files": [JSX_IN_JS] });
    let call_sites = json!({ "type": "callSites", "file": JSX_IN_JS, "exportName": "setting" });
    for other in [symbols, call_sites] {
        let expected = analyze(std::slice::from_ref(&other)).unwrap_err();
        assert!(expected.contains("widget.js"), "{expected}");
        assert_eq!(analyze(&[query.clone(), other]).unwrap_err(), expected);
    }
    alone
}
