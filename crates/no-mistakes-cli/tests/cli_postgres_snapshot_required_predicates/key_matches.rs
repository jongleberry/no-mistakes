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
