use super::super::analyze_project_json_impl;
use super::{string_literal_files, AnalyzeProjectOptions};
use serde_json::{json, Value};
use std::path::PathBuf;

fn root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/analyze-project-string-literals/project"),
    )
}

fn query() -> Value {
    json!({
        "files": [
            "src/messages.ts",
            "src/page.ts",
            "src/broken.ts",
            "src/recovered.ts",
            "playwright.config.ts",
            "../external/outside.ts",
            "missing.ts",
            ".no-mistakes.yml",
        ],
        "pattern": r"nav\..+",
        "prefixes": ["nav."],
    })
}

fn standalone() -> Value {
    let mut options = query();
    options["root"] = json!(root());
    serde_json::from_str(
        &crate::queries::string_literals::string_literals_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap()
}

type Observer = std::sync::Arc<no_mistakes::diagnostics::InvocationObserver>;

fn analyze(other_reports: Vec<Value>) -> (Value, Observer) {
    let mut request = query();
    request["type"] = json!("stringLiterals");
    let mut reports = vec![request];
    reports.extend(other_reports);
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root(), "reports": reports }).to_string(),
        ))
        .unwrap()
    };
    let mut output: Value = serde_json::from_str(&output).unwrap();
    (output["reports"][0]["result"].take(), observer)
}

#[test]
fn the_report_matches_the_standalone_query_alone_and_in_a_batch() {
    let expected = standalone();
    let values: Vec<_> = expected["literals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["value"].as_str().unwrap())
        .collect();
    assert_eq!(
        values,
        [
            "nav.outside",
            "nav.tests",
            "nav.title",
            "nav.body",
            "nav.page",
            "nav.recovered",
            "nav.value",
            "nav.top"
        ]
    );
    let gaps: Vec<_> = expected["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gap| {
            (
                gap["file"].as_str().unwrap(),
                gap["reason"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        gaps,
        [
            (".no-mistakes.yml", "unsupported-file"),
            ("missing.ts", "operational-error"),
            ("src/broken.ts", "parse-error"),
            ("src/recovered.ts", "parse-error")
        ]
    );

    let dependencies = json!({ "type": "dependencies", "files": ["src/page.ts"] });
    for others in [
        vec![],
        vec![dependencies.clone()],
        vec![dependencies.clone(), json!({ "type": "check" })],
        vec![json!({ "type": "playwrightEdges" })],
    ] {
        let (report, _) = analyze(others.clone());
        assert_eq!(report, expected, "beside {others:?}");
    }
}

/// Every file of the fixture project that the request reaches, parsed once.
const PARSED_FILES: u64 = 6;

#[test]
fn the_report_shares_the_read_and_parse_with_dependencies() {
    let (_, observer) = analyze(vec![
        json!({ "type": "dependencies", "files": ["src/page.ts"] }),
    ]);

    let reads = observer.source_read_snapshot();
    assert!(
        reads.contains_key(&root().join("src/page.ts")),
        "{reads:#?}"
    );
    assert!(reads.values().all(|count| *count == 1), "{reads:#?}");
    let work = observer.snapshot().work;
    assert_eq!(work["parse.files"], PARSED_FILES, "{work:#?}");
}

#[test]
fn an_invalid_filter_fails_the_whole_request() {
    let error = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": root(),
            "reports": [{ "type": "stringLiterals", "files": ["missing.ts"], "prefixes": [""] }]
        })
        .to_string(),
    ))
    .unwrap_err();

    assert!(
        error
            .reason
            .contains("prefixes must not contain an empty string"),
        "{error}"
    );
}

#[test]
fn only_string_literal_requests_add_their_files_to_the_fact_pass() {
    let options: AnalyzeProjectOptions = serde_json::from_value(json!({
        "root": root(),
        "reports": [
            { "type": "stringLiterals", "files": ["../external/outside.ts"] },
            { "type": "dependencies", "files": ["src/page.ts"] },
        ],
    }))
    .unwrap();

    let files = string_literal_files(&options).unwrap();

    assert_eq!(
        files,
        [root().parent().unwrap().join("external/outside.ts")]
    );
}

#[test]
fn symbols_and_call_sites_beside_it_keep_the_extension_based_parse() {
    super::static_call_properties_tests::assert_parity(json!({ "type": "stringLiterals" }));
}
