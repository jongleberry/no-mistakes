use super::{check, fixture, fs, json};

#[test]
fn baseline_ratchet_counts_native_explicit_columns_occurrences_before_display_dedup() {
    let kind = "advisory:postgres-explicit-columns";
    let initial =
        crate::saved_fixture::materialize_path(&fixture("native-explicit-columns-same-line"));
    let (status, report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["advisories"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"][kind],
        json!({"new": 0, "baselined": 2, "exempted": 0, "stale": 0}),
        "{report}"
    );
    let sites = report["baselineRatchet"]["baselined"].as_array().unwrap();
    assert_eq!(sites.len(), 2, "{report}");
    assert_ne!(sites[0]["fingerprint"], sites[1]["fingerprint"], "{report}");
    let baseline = initial.path().join(".no-mistakes-baseline.json");

    let reflowed =
        crate::saved_fixture::materialize_path(&fixture("native-explicit-columns-reflowed"));
    fs::copy(
        &baseline,
        reflowed.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(reflowed.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"][kind],
        json!({"new": 0, "baselined": 2, "exempted": 0, "stale": 0}),
        "{report}"
    );

    let duplicate =
        crate::saved_fixture::materialize_path(&fixture("native-explicit-columns-duplicate"));
    fs::copy(
        baseline,
        duplicate.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(duplicate.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["advisories"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"][kind],
        json!({"new": 1, "baselined": 2, "exempted": 0, "stale": 0}),
        "{report}"
    );
}
