use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
const RULE: &str = "postgres-required-predicates";

#[test]
fn postgres_required_predicates_key_matches_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "key-matches");
    let cases = [
        "off", "on", "scopes", "ignore", "invalid", "empty", "proofs", "skipped",
    ]
    .map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_key_matches",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
    let rules = |name: &str| reports[name]["report"]["rules"].as_array().unwrap();
    assert_eq!(reports["invalid"]["exitCode"], 2);
    assert_eq!(rules("on").len(), 4);
    assert_eq!(reports["empty"]["exitCode"], 2);
    assert_eq!(rules("ignore").len(), 1);
    let mut definite = rules("proofs")
        .iter()
        .filter(|finding| finding["target"] != "unanalyzable")
        .collect::<Vec<_>>();
    let mut ignored = rules("skipped").iter().collect::<Vec<_>>();
    let by_site = |finding: &&serde_json::Value| {
        (
            finding["file"].to_string(),
            finding["line"].as_u64().unwrap(),
        )
    };
    definite.sort_by_key(by_site);
    ignored.sort_by_key(by_site);
    assert_eq!(definite, ignored);
    assert_eq!(definite.len(), 9);
    assert_eq!(rules("proofs").len(), 25);
    let mut lines = rules("scopes")
        .iter()
        .map(|rule| rule["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 13, 15, 16, 17, 19, 20, 23, 24, 25, 26, 30]
    );
    let old = rules("off");
    assert_eq!(old.len(), 1);
    assert_eq!(
        rules("on")
            .iter()
            .filter(|r| r["message"].as_str().unwrap().contains("required column"))
            .collect::<Vec<_>>(),
        old.iter().collect::<Vec<_>>()
    );
}

#[test]
fn postgres_required_predicates_using_match_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "using-match");
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_using_match",
        &[("on", root.clone(), root.join("on.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
    let report = &reports["on"]["report"];
    let mut lines = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [3, 4, 5, 8]);
    assert_eq!(report["advisories"][0]["line"], 6);
}

#[test]
fn postgres_required_predicates_explain_analyse_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "explain-analyse");
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_explain_analyse",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["on"]["report"];
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["advisories"], serde_json::json!([]));
    let mut lines = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 35]);
}

#[test]
fn postgres_required_predicates_explain_unknown_option_reported_by_check_and_require_matches() {
    let root = rules_path(RULE, "fixture", "explain-unknown-option");
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_explain_unknown_option",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["on"]["report"];
    assert_eq!(reports["on"]["exitCode"], 1);
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["advisories"], serde_json::json!([]));
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    let mut lines = Vec::new();
    for finding in findings {
        assert_eq!(finding["target"], "unanalyzable", "{finding:?}");
        lines.push(finding["line"].as_u64().unwrap());
    }
    lines.sort_unstable();
    assert_eq!(lines, [1, 2]);

    let sql = std::fs::read_to_string(root.join("queries.sql")).unwrap();
    let statement_lines: Vec<&str> = sql.lines().filter(|line| !line.trim().is_empty()).collect();
    assert_eq!(statement_lines.len(), 3);
    let request = serde_json::json!({
        "inputs": [
            { "fileName": "queries.sql", "sql": sql },
            { "fileName": "analyze-range-table", "sql": statement_lines[0] },
            { "fileName": "analyse-range-table", "sql": statement_lines[1] },
            { "fileName": "analyse-false", "sql": statement_lines[2] },
        ],
        "requireMatches": [{
            "sourceTable": "posts",
            "sourceColumn": "id",
            "table": "eligibility",
            "column": "post_id",
        }],
    });
    let batch: no_mistakes_postgres_rules::required_predicates::MatchBatch =
        serde_json::from_value(request).unwrap();
    let evaluated = serde_json::to_value(
        no_mistakes_postgres_rules::required_predicates::evaluate_matches(batch).unwrap(),
    )
    .unwrap();
    let rows = evaluated.as_array().unwrap();
    for idx in [0, 1, 2] {
        assert_eq!(rows[idx]["status"], "incomplete", "{rows:?}");
        assert_eq!(
            rows[idx]["incompleteReasons"],
            serde_json::json!(["incomplete-query"])
        );
    }
    assert_eq!(rows[3]["status"], "noProtectedReads", "{rows:?}");
    assert_eq!(rows[3]["incompleteReasons"], serde_json::json!([]));
}
