use super::*;

#[path = "fact_panic.rs"]
mod fact_panic;

fn partial_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check")
            .join(name),
    )
}

#[test]
fn analyze_project_check_matches_standalone_partial_report() {
    for name in ["partial-source", "partial-playwright"] {
        let root = partial_fixture(name);
        let result = analyze_project_check_result(&root);
        assert_eq!(result, standalone_check_result(&root));
        assert!(!result["incomplete"].as_array().unwrap().is_empty());
    }
}

#[test]
fn analyze_project_check_preserves_suppressions_on_incomplete_playwright_parse() {
    let root = partial_fixture("partial-playwright-parse");
    let result = analyze_project_check_result(&root);
    assert_eq!(result, standalone_check_result(&root));
    let incomplete = result["incomplete"].as_array().unwrap();
    assert!(
        incomplete.iter().any(|entry| {
            entry["consumer"] == "playwright-coverage"
                && entry["file"]
                    .as_str()
                    .is_some_and(|file| file.ends_with("playwright.config.ts"))
                && entry["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("syntax error: "))
        }),
        "expected incomplete Playwright parse diagnostic: {result:#}"
    );
    let rules = result["rules"].as_array().unwrap();
    assert!(
        !rules.iter().any(|finding| {
            finding["rule"] == "unused-disable-directive"
                && finding["file"]
                    .as_str()
                    .is_some_and(|file| file.ends_with("page.tsx"))
        }),
        "incomplete Playwright parse must not flag web/app/page.tsx suppression as unused: {result:#}"
    );
    assert!(rules.is_empty(), "expected no rule findings: {result:#}");
}

#[test]
fn independent_check_scopes_share_sources_without_sharing_failures() {
    let root = partial_fixture("partial-source");
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "reports": [
                {"type": "check", "config": root.join(".no-mistakes.yml")},
                {"type": "check", "config": root.join("valid.yml")}
            ]
        })
        .to_string(),
    ))
    .unwrap();
    let output: Value = serde_json::from_str(&output).unwrap();
    assert!(output["reports"][0]["result"]["incomplete"].is_array());
    assert!(
        output["reports"][1]["result"].get("incomplete").is_none(),
        "{output}"
    );
}

#[path = "graph_partial.rs"]
mod graph_partial;

#[test]
fn queue_queries_keep_unread_warnings_separate_from_check_incompleteness() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/queue-ast-hop/partial-failures/fixture"),
    );
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
    ))
    .unwrap();
    let output: Value = serde_json::from_str(&output).unwrap();
    assert!(output["reports"][0]["result"]["incomplete"].is_array());
    let mixed = analyze_project_json_impl(crate::options::test_json_arg(
        json!({"root": root, "reports": [
            {"type": "check"}, {"type": "queueCheck", "includeDiagnostics": true}
        ]})
        .to_string(),
    ))
    .unwrap();
    let mixed: Value = serde_json::from_str(&mixed).unwrap();
    let reports = &mixed["reports"];
    assert_eq!(reports[0], output["reports"][0]);
    let standalone = crate::queue_check_json_impl(json!({
        "root": root, "includeDiagnostics": true
    }))
    .unwrap();
    let standalone: Value = serde_json::from_str(&standalone).unwrap();
    assert_eq!(reports[1]["result"], standalone);

    let diagnostics = reports[1]["result"]["diagnostics"].as_array().unwrap();
    for path in ["src/broken.ts", "src/unrelated.ts"] {
        assert!(diagnostics.iter().any(|row| row["file"] == path));
    }
}

#[test]
fn duplicate_body_baselines_are_independent_in_batched_checks() {
    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let saved = fixture.parent().unwrap().join("review/batched");
    let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = materialized.path();
    let roots = [root.join("disk"), root.join("memory")];
    let standalone: Vec<Value> = roots
        .iter()
        .map(|root| {
            let options = crate::options::test_json_arg(json!({ "root": root }));
            serde_json::from_str(&crate::check_json_impl(options).unwrap()).unwrap()
        })
        .collect();
    assert_eq!(standalone[0]["advisories"], standalone[1]["advisories"]);
    let fingerprints = standalone
        .iter()
        .map(|report| {
            report["baselineRatchet"]["new"][0]["fingerprint"]
                .as_str()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_ne!(fingerprints[0], fingerprints[1]);

    let options = crate::options::test_json_arg(json!({
        "root": root,
        "reports": [
            { "type": "check", "root": roots[0] },
            { "type": "check", "root": roots[1] }
        ]
    }));
    let aggregate: Value =
        serde_json::from_str(&analyze_project_json_impl(options).unwrap()).unwrap();
    for (index, expected) in standalone.iter().enumerate() {
        assert_eq!(&aggregate["reports"][index]["result"], expected);
    }
}
