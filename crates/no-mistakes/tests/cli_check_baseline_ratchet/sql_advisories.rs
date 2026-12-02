use super::{check, fixture};
use serde_json::json;
use std::{fs, path::PathBuf};

#[test]
fn baseline_ratchet_tracks_complete_sql_for_advisory_findings() {
    let initial = crate::saved_fixture::materialize_path(&fixture("advisory-initial"));
    let (status, report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let current = fixture("advisory-current");
    assert_eq!(
        fs::read(initial.path().join(".no-mistakes-baseline.json")).unwrap(),
        fs::read(current.join(".no-mistakes-baseline.json")).unwrap(),
    );
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_sql_advisories",
        &[("advisories", current, PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["advisories"]["report"];
    let baseline = &report["baselineRatchet"];
    assert_eq!(
        baseline["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 2, "baselined": 2, "exempted": 0, "stale": 2}),
        "{report}",
    );
    assert_eq!(
        baseline["counts"]["advisory:postgres-no-offset"],
        json!({"new": 4, "baselined": 3, "exempted": 0, "stale": 1}),
        "{report}",
    );
    assert_eq!(
        baseline["counts"]["unanalyzable"],
        json!({"new": 2, "baselined": 2, "exempted": 0, "stale": 2}),
        "{report}",
    );
}

#[test]
fn baseline_ratchet_preserves_native_advisories_when_native_sql_is_disabled() {
    let current = crate::saved_fixture::materialize_path(&fixture("advisory-current"));
    let path = current.path().join(".no-mistakes-baseline.json");
    let native_entries = |entries: &serde_json::Value| {
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| {
                entry["file"].as_str().unwrap().ends_with(".sql")
                    && entry["kind"] == "advisory:postgres-no-offset"
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let read_document =
        || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    let original = native_entries(&read_document()["entries"]);
    assert_eq!(original.len(), 4);
    let config = ["--config", "baseline-advisory-only.yml"];
    let (_, report) = check(current.path(), &config);
    assert!(
        native_entries(&report["baselineRatchet"]["stale"]).is_empty(),
        "{report}"
    );
    let (status, refreshed) = check(current.path(), &[config[0], config[1], "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(native_entries(&read_document()["entries"]), original);
}
