use super::{check, fixture};
use serde_json::json;
use std::fs;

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
    let (status, report) = check(&current, &[]);
    assert_eq!(status, 1, "{report}");
    let baseline = &report["baselineRatchet"];
    assert_eq!(
        baseline["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 1, "baselined": 1, "exempted": 0, "stale": 1}),
        "{report}",
    );
    assert_eq!(
        baseline["counts"]["advisory:postgres-no-offset"],
        json!({"new": 4, "baselined": 1, "exempted": 0, "stale": 1}),
        "{report}",
    );
    assert_eq!(baseline["baselined"][0]["line"], 3);
    assert_eq!(baseline["baselined"][1]["line"], 5);
    assert_eq!(baseline["new"][0]["line"], 6);
    assert_eq!(baseline["new"][1]["file"], "src/offsets.py");
    assert_eq!(baseline["new"][2]["file"], "src/offsets.rs");
    assert_eq!(baseline["new"][3]["file"], "src/offsets.ts");
    assert_eq!(baseline["new"][4]["line"], 9);
}
