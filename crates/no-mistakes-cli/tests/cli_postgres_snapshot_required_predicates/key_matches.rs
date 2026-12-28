use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
const RULE: &str = "postgres-required-predicates";

#[test]
fn postgres_required_predicates_key_matches_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "key-matches");
    let cases = ["off", "on", "scopes", "ignore", "invalid", "empty"]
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
