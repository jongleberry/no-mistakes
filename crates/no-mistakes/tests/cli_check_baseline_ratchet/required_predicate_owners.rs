use super::*;

#[test]
fn baseline_ratchet_counts_repeated_required_predicates_at_one_helper() {
    let fixture = fixture("required-predicate-helper-owners");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:postgres-required-predicates";
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );
    fs::copy(
        root.join("replacement/caller.mts"),
        root.join("src/caller.mts"),
    )
    .unwrap();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_required_predicate_owners",
        &[("grown", root.to_path_buf(), PathBuf::new())],
        &[],
        &[],
    );
    let grown = &reports["grown"]["report"];
    assert_eq!(reports["grown"]["exitCode"], 1, "{grown}");
    assert_eq!(grown["advisories"].as_array().unwrap().len(), 1, "{grown}");
    assert_eq!(
        grown["advisories"][0]["file"], "src/eligibility.mts",
        "{grown}"
    );
    assert_eq!(
        grown["baselineRatchet"]["counts"][kind],
        json!({"new": 1, "baselined": 1, "exempted": 0, "stale": 0}),
        "{grown}"
    );
}

#[test]
fn baseline_ratchet_prunes_fixed_helper_through_the_executor_scope() {
    let fixture = fixture("required-predicate-helper-owners");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let kind = "advisory:postgres-required-predicates";
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );
    let helper = root.join("src/eligibility.mts");
    fs::copy(root.join("replacement/eligibility.mts"), &helper).unwrap();
    let (status, resolved) = check(root, &[]);
    assert_eq!(status, 1, "{resolved}");
    assert_eq!(
        resolved["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{resolved}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    fs::copy(fixture.join("src/eligibility.mts"), &helper).unwrap();
    let (status, restored) = check(root, &[]);
    assert_eq!(status, 1, "{restored}");
    assert_eq!(
        restored["baselineRatchet"]["counts"][kind]["new"], 1,
        "{restored}"
    );
}
