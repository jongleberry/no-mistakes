use super::*;

#[test]
fn legacy_advisory_baseline_passes_and_migrates_without_accepting_new_debt() {
    let source = fixture("legacy-advisory-fingerprint-upgrade");
    let expected_counts = json!({
        "advisory:no-empty-or-comments-only-files": {"baselined": 1, "exempted": 0, "new": 0, "stale": 0},
        "advisory:postgres-explicit-columns": {"baselined": 2, "exempted": 0, "new": 0, "stale": 0},
        "advisory:postgres-no-offset": {"baselined": 1, "exempted": 0, "new": 0, "stale": 0},
        "advisory:postgres-sql-shape-policy": {"baselined": 2, "exempted": 0, "new": 0, "stale": 0},
        "advisory:unused-disable-directive": {"baselined": 1, "exempted": 0, "new": 0, "stale": 0},
    });

    let copy = super::super::saved_fixture::materialize_path(&source);
    let baseline_path = copy.path().join(".no-mistakes-baseline.json");
    let before_doc: Value = serde_json::from_slice(&fs::read(&baseline_path).unwrap()).unwrap();

    let (status, report) = check(copy.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"], expected_counts,
        "{report}"
    );

    let (status, report) = check(copy.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(
        report["baselineRatchet"]["counts"], expected_counts,
        "{report}"
    );

    let after_doc: Value = serde_json::from_slice(&fs::read(&baseline_path).unwrap()).unwrap();
    let before_entries = before_doc["entries"].as_array().unwrap();
    let after_entries = after_doc["entries"].as_array().unwrap();
    assert_eq!(after_entries.len(), before_entries.len());
    for (old, new) in before_entries.iter().zip(after_entries.iter()) {
        assert_eq!(old["kind"], new["kind"]);
        assert_eq!(old["file"], new["file"]);
        assert_ne!(
            old["fingerprint"], new["fingerprint"],
            "expected legacy fingerprint migration for {old}"
        );
    }
    let helper_entry = after_entries
        .iter()
        .find(|entry| entry["file"] == "src/helper.ts")
        .unwrap();
    assert_eq!(
        helper_entry["analysisProfiles"],
        json!(["sql-advisory-owner:src/consumer.ts"])
    );

    let (status, report) = check(copy.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"], expected_counts,
        "{report}"
    );

    let with_new = super::super::saved_fixture::materialize_path(&source);
    let (status, report) = check(
        with_new.path(),
        &["--config", "with-new-debt.yml", "--write-baseline"],
    );
    assert_eq!(status, 1, "{report}");
    assert_eq!(report["baselineRatchet"]["stale"], json!([]));
    assert_eq!(
        report["baselineRatchet"]["new"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        report["baselineRatchet"]["new"][0]["file"],
        "extra/added.ts"
    );
    assert_eq!(
        fs::read(with_new.path().join(".no-mistakes-baseline.json")).unwrap(),
        fs::read(&baseline_path).unwrap()
    );

    let edited = super::super::saved_fixture::materialize_path(&source);
    fs::copy(
        source.join("replacement/db/queries.sql"),
        edited.path().join("db/queries.sql"),
    )
    .unwrap();
    let (status, report) = check(edited.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-no-offset"],
        json!({"baselined": 0, "exempted": 0, "new": 1, "stale": 1}),
        "{report}"
    );
}

#[test]
fn legacy_advisory_current_baseline_migrates_byte_for_byte() {
    let work = super::super::saved_fixture::materialize_path(&fixture("advisory-initial"));
    let legacy = fixture("legacy-advisory-fingerprint-upgrade")
        .join("advisory-current-legacy-baseline.json");
    let target = work.path().join(".no-mistakes-baseline.json");
    fs::copy(&legacy, &target).unwrap();

    let (status, report) = check(work.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["new"], json!([]));
    assert_eq!(report["baselineRatchet"]["stale"], json!([]));

    let expected = fixture("advisory-current").join(".no-mistakes-baseline.json");
    assert_eq!(fs::read(&target).unwrap(), fs::read(expected).unwrap());
}

#[test]
fn legacy_same_line_sweeps_with_distinct_reasons_migrate_without_dropping_allowances() {
    let source = fixture("legacy-advisory-fingerprint-upgrade/same-line-sweeps");
    let work = super::super::saved_fixture::materialize_path(&source);
    let baseline = work.path().join(".no-mistakes-baseline.json");
    let before: Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();

    let (status, report) = check(work.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"baselined": 2, "exempted": 0, "new": 0, "stale": 0}),
        "{report}"
    );

    let (status, report) = check(work.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["baselineUpdated"], true);
    let after: Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();
    assert_eq!(after["entries"].as_array().unwrap().len(), 2);
    assert_ne!(after["entries"], before["entries"]);

    let (status, report) = check(work.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"baselined": 2, "exempted": 0, "new": 0, "stale": 0}),
        "{report}"
    );
}

#[test]
fn legacy_shared_prefix_sweeps_do_not_steal_standalone_allowances() {
    let source = fixture("legacy-advisory-fingerprint-upgrade/competing-sweeps");
    let work = super::super::saved_fixture::materialize_path(&source);
    let baseline = work.path().join(".no-mistakes-baseline.json");
    let before: Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();

    let (status, report) = check(work.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"baselined": 3, "exempted": 0, "new": 0, "stale": 0}),
        "{report}"
    );

    let (status, report) = check(work.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["baselineUpdated"], true);
    let after: Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();
    let total_count: u64 = after["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["count"].as_u64().unwrap())
        .sum();
    assert_eq!(total_count, 3);
    assert_ne!(after["entries"], before["entries"]);

    let (status, report) = check(work.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"baselined": 3, "exempted": 0, "new": 0, "stale": 0}),
        "{report}"
    );
}
