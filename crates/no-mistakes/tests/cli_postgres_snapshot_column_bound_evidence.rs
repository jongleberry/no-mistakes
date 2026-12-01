use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn column_bound_catalog_evidence_check_json_snapshot() {
    let root = rules_path("postgres-bounded-statements", "fixture", "column-proof");
    let cases = [
        ("valid", ".no-mistakes.yml"),
        ("wrong_index", "wrong-index.yml"),
        ("wrong_column", "wrong-column.yml"),
        ("unvalidated", "unvalidated-check.yml"),
        ("after_trigger", "after-trigger.yml"),
        ("applications", "advisory-applications.yml"),
        ("qualified_checks", "qualified-checks.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), root.join(config)));
    let reports = assert_saved_fixture_report("postgres_column_bound_evidence", &cases, &[], &[]);
    let valid = &reports["valid"];
    assert_eq!(valid["exitCode"], 0);
    let advice = valid["report"]["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0]["target"], "column-bounds-evidence");
    assert_eq!(reports["qualified_checks"]["exitCode"], 0);
    let applications = &reports["applications"];
    assert_eq!(applications["exitCode"], 0);
    assert_eq!(
        applications["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for (label, _, _) in &cases[1..5] {
        assert_eq!(reports[label]["exitCode"], 1, "{label}");
        assert_eq!(
            reports[label]["report"]["incomplete"][0]["consumer"], "postgres-bounded-statements",
            "{label}"
        );
    }
}
