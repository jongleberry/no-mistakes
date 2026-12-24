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

#[test]
fn legacy_ownerless_imported_advisory_recovers_when_caller_is_already_fixed() {
    let fixture = fixture("partial-coverage-preservation/imported-advisory-owner");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");
    fs::copy(root.join("legacy-ownerless-baseline.json"), &baseline).unwrap();
    let kind = "advisory:postgres-sql-shape-policy";

    // While the broken caller is excluded, keep the pre-upgrade ownerless allowance.
    let (status, excluded) = check(
        root,
        &["--config", "caller-excluded.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{excluded}");
    let preserved: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 1);

    // Fixing the caller before ever refreshing lets check report stale and prune on refresh.
    fs::copy(
        root.join("replacement/caller.ts"),
        root.join("src/caller.ts"),
    )
    .unwrap();
    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    assert_eq!(
        stale["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{stale}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let pruned: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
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
fn imported_sql_advisory_transfers_allowance_when_caller_is_renamed() {
    let fixture = fixture("partial-coverage-preservation/imported-advisory-owner");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");
    let kind = "advisory:postgres-sql-shape-policy";

    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );

    // Renaming the covered caller inherits the allowance instead of failing CI.
    fs::rename(
        root.join("src/caller.ts"),
        root.join("src/renamed-caller.ts"),
    )
    .unwrap();
    let (status, renamed) = check(root, &[]);
    assert_eq!(status, 0, "{renamed}");
    assert_eq!(
        renamed["baselineRatchet"]["counts"][kind],
        json!({"baselined": 1, "exempted": 0, "new": 0, "stale": 0}),
        "{renamed}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let updated: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(
        updated["entries"][0]["analysisProfiles"],
        json!(["sql-advisory-owner:src/renamed-caller.ts"])
    );

    // A partial run excluding the recorded owner must not let a new caller steal its slot.
    fs::copy(
        fixture.join("src/caller.ts"),
        root.join("replacement/caller.ts"),
    )
    .unwrap();
    let (status, partial) = check(root, &["--config", "replacement-only.yml"]);
    assert_eq!(status, 1, "{partial}");
    assert_eq!(
        partial["baselineRatchet"]["counts"][kind]["new"], 1,
        "{partial}"
    );
    assert_eq!(partial["baselineRatchet"]["stale"], json!([]), "{partial}");

    // Fixing an existing caller in place while adding a separate caller must not transfer its slot.
    fs::copy(
        fixture.join("replacement/caller.ts"),
        root.join("src/renamed-caller.ts"),
    )
    .unwrap();
    fs::copy(fixture.join("src/caller.ts"), root.join("src/report.ts")).unwrap();
    let (status, replaced) = check(root, &[]);
    assert_eq!(status, 1, "{replaced}");
    assert_eq!(
        replaced["baselineRatchet"]["counts"][kind],
        json!({"baselined": 0, "exempted": 0, "new": 1, "stale": 1}),
        "{replaced}"
    );
}

#[test]
fn remaining_catalog_rules_prune_when_resolved_and_preserve_when_excluded() {
    let fixture = fixture("partial-coverage-preservation/catalog-advisories");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");
    let kinds = [
        "advisory:postgres-required-comments",
        "advisory:postgres-column-naming",
        "advisory:postgres-object-naming",
    ];

    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    for kind in kinds {
        assert_eq!(
            initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
            "{kind}: {initial}"
        );
    }

    fs::copy(
        root.join("replacement/schema.json"),
        root.join("schema.json"),
    )
    .unwrap();
    let (status, excluded) = check(root, &["--config", "rule-excluded.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{excluded}");
    let preserved: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 3);

    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    for kind in kinds {
        assert_eq!(
            stale["baselineRatchet"]["counts"][kind]["stale"], 1,
            "{kind}: {stale}"
        );
    }

    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    let pruned: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(pruned["entries"], json!([]));

    fs::copy(fixture.join("schema.json"), root.join("schema.json")).unwrap();
    let (status, recurred) = check(root, &[]);
    assert_eq!(status, 1, "{recurred}");
    for kind in kinds {
        assert_eq!(
            recurred["baselineRatchet"]["counts"][kind]["new"], 1,
            "{kind}: {recurred}"
        );
    }
}

#[test]
fn partial_refresh_preserves_excluded_standalone_builder_allowance() {
    let fixture = fixture("partial-coverage-preservation/standalone-builder");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");
    let kind = "advisory:postgres-sql-shape-policy";

    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 2,
        "{initial}"
    );

    let (status, narrow) = check(root, &["--config", "narrow.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{narrow}");
    let preserved: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 2);

    let (status, restored) = check(root, &[]);
    assert_eq!(status, 0, "{restored}");
    assert_eq!(
        restored["baselineRatchet"]["counts"][kind],
        json!({"baselined": 2, "exempted": 0, "new": 0, "stale": 0}),
        "{restored}"
    );
}

#[test]
fn forced_tsconfig_alias_preserves_excluded_legacy_caller_allowance() {
    let fixture = fixture("partial-coverage-preservation/forced-tsconfig-alias");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let baseline = root.join(".no-mistakes-baseline.json");

    let (status, partial) = check(
        root,
        &[
            "--tsconfig",
            "tsconfig.ci.json",
            "--config",
            "caller-excluded.yml",
            "--write-baseline",
        ],
    );
    assert_eq!(status, 0, "{partial}");
    let preserved: Value = serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(preserved["entries"].as_array().unwrap().len(), 1);
    assert_eq!(preserved["entries"][0]["file"], "lib/helper.ts");
}

#[test]
fn an_uncovered_caller_preserves_the_legacy_ownerless_allowance() {
    for case in [
        "legacy-ownerless-barrel",
        "legacy-ownerless-opaque",
        "legacy-ownerless-conditional-require",
    ] {
        let fixture = fixture(&format!("partial-coverage-preservation/{case}"));
        let saved = super::super::saved_fixture::materialize_path(&fixture);
        let root = saved.path();
        let baseline = root.join(".no-mistakes-baseline.json");

        let (status, refreshed) = check(root, &["--write-baseline"]);
        assert_eq!(status, 0, "{case}: {refreshed}");
        let preserved: Value =
            serde_json::from_str(&fs::read_to_string(&baseline).unwrap()).unwrap();
        assert_eq!(preserved["entries"].as_array().unwrap().len(), 1, "{case}");
        assert_eq!(preserved["entries"][0]["file"], "lib/helper.ts", "{case}");
    }
}

#[test]
fn legacy_ownerless_parameter_builder_prunes_but_executor_stays() {
    for (replacement, stale) in [(None, true), (Some("executed.ts"), false)] {
        let fixture = fixture("partial-coverage-preservation/legacy-builder");
        let saved = super::super::saved_fixture::materialize_path(&fixture);
        let root = saved.path();
        if let Some(file) = replacement {
            fs::copy(root.join(file), root.join("lib/helper.ts")).unwrap();
        }
        let (code, report) = check(root, &[]);
        assert_eq!(code, i32::from(stale), "{report}");
        assert_eq!(
            report["baselineRatchet"]["stale"].as_array().unwrap().len(),
            usize::from(stale)
        );
        let (code, refreshed) = check(root, &["--write-baseline"]);
        assert_eq!(code, 0, "{refreshed}");
        let saved: Value =
            serde_json::from_slice(&fs::read(root.join(".no-mistakes-baseline.json")).unwrap())
                .unwrap();
        assert_eq!(saved["entries"].as_array().unwrap().is_empty(), stale);
    }
}

#[test]
fn legacy_ownerless_live_fragment_requires_catalog_independent_shapes() {
    const ENV: &str = "NO_MISTAKES_TEST_POSTGRES_URL";
    if std::env::var_os(ENV).is_none() {
        return;
    }
    let fixture = fixture("partial-coverage-preservation/legacy-builder");
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    fs::copy(root.join("standalone.ts"), root.join("lib/helper.ts")).unwrap();
    for (config, stale) in [(".no-mistakes.yml", true), ("catalog.yml", false)] {
        let (code, report) = check(root, &["--config", config, "--connection-env", ENV]);
        assert_eq!(code, i32::from(stale), "{report}");
        assert_eq!(
            report["baselineRatchet"]["stale"].as_array().unwrap().len(),
            usize::from(stale)
        );
    }
}

#[test]
fn legacy_ownerless_builder_check_json_snapshot() {
    let root = fixture("partial-coverage-preservation/legacy-builder");
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_legacy_builder",
        &[
            ("shape", root.clone(), root.join(".no-mistakes.yml")),
            ("explicit", root.clone(), root.join("explicit.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["shape"]["exitCode"], 1);
    assert_eq!(reports["explicit"]["exitCode"], 0);
    assert_eq!(
        reports["explicit"]["report"]["baselineRatchet"]["stale"],
        json!([])
    );
}
