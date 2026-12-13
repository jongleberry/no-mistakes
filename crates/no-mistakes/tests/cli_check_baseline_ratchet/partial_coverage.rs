use super::*;

#[test]
fn imported_sql_advisory_uses_executor_file_for_coverage() {
    let fixture = fixture("partial-coverage-preservation/imported-advisory-owner");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let kind = "advisory:postgres-sql-shape-policy";
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );
    let saved_baseline: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(saved_baseline["entries"][0]["file"], "lib/helper.ts");
    assert_eq!(
        saved_baseline["entries"][0]["analysisProfiles"],
        json!(["sql-advisory-owner:src/caller.ts"])
    );

    fs::copy(
        root.join("replacement/caller.ts"),
        root.join("src/caller.ts"),
    )
    .unwrap();
    let (status, excluded) = check(
        root,
        &["--config", "caller-excluded.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{excluded}");
    let still_preserved: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(still_preserved["entries"].as_array().unwrap().len(), 1);

    let (status, resolved) = check(root, &[]);
    assert_eq!(status, 1, "{resolved}");
    assert_eq!(
        resolved["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{resolved}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let pruned: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(pruned["entries"], json!([]));

    fs::copy(fixture.join("src/caller.ts"), root.join("src/caller.ts")).unwrap();
    let (status, recurred) = check(root, &[]);
    assert_eq!(status, 1, "{recurred}");
    assert_eq!(
        recurred["baselineRatchet"]["counts"][kind]["new"], 1,
        "{recurred}"
    );
}

#[test]
fn legacy_ownerless_imported_advisory_baseline_upgrades_on_refresh() {
    let fixture = fixture("partial-coverage-preservation/imported-advisory-owner");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");
    fs::copy(root.join("legacy-ownerless-baseline.json"), &baseline).unwrap();
    let kind = "advisory:postgres-sql-shape-policy";
    let (status, check_report) = check(root, &[]);
    assert_eq!(status, 0, "{check_report}");
    assert_eq!(
        check_report["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{check_report}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let upgraded: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(
        upgraded["entries"][0]["analysisProfiles"],
        json!(["sql-advisory-owner:src/caller.ts"])
    );
}

#[test]
fn explicitly_selected_non_sql_extension_collects_and_prunes_parse_gaps() {
    let fixture = fixture("partial-coverage-preservation/selected-psql");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"]["unanalyzable"]["baselined"], 1,
        "{initial}"
    );
    assert_eq!(
        initial["baselineRatchet"]["baselined"][0]["file"],
        "db/schema.psql"
    );

    fs::copy(
        root.join("replacement/schema.psql"),
        root.join("db/schema.psql"),
    )
    .unwrap();
    let (status, partial) = check(root, &["--config", "other-sql.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{partial}");
    let preserved: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 1);

    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    assert_eq!(
        stale["baselineRatchet"]["counts"]["unanalyzable"]["stale"], 1,
        "{stale}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let pruned: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(pruned["entries"], json!([]));
}

#[test]
fn catalog_counts_advisory_prunes_when_resolved_and_preserves_when_excluded() {
    let fixture = fixture("partial-coverage-preservation/catalog-counts");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let kind = "advisory:postgres-catalog-counts";
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );

    fs::copy(
        root.join("replacement/counts.json"),
        root.join("counts.json"),
    )
    .unwrap();
    let (status, excluded) = check(root, &["--config", "rule-excluded.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{excluded}");
    let preserved: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 1);

    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    assert_eq!(
        stale["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{stale}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let pruned: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(pruned["entries"], json!([]));

    fs::copy(fixture.join("counts.json"), root.join("counts.json")).unwrap();
    let (status, recurred) = check(root, &[]);
    assert_eq!(status, 1, "{recurred}");
    assert_eq!(
        recurred["baselineRatchet"]["counts"][kind]["new"], 1,
        "{recurred}"
    );
}

#[test]
fn broad_sql_include_skips_non_sql_files_for_sql_extension_rules() {
    let root = fixture("partial-coverage-preservation/broad-sql-include");
    let (status, report) = check(&root, &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["new"], json!([]), "{report}");
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
}
