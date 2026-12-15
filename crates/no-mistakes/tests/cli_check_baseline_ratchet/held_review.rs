use super::*;

#[test]
fn baseline_ratchet_preserves_rule_local_routine_and_overlapping_executor_gaps() {
    let (status, report) = check(&fixture("held-review"), &[]);
    assert_eq!(status, 1, "{report}");
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("stored routine body could not be resolved")
        }),
        "{report}"
    );
    assert!(
        report["baselineRatchet"]["new"]
            .as_array()
            .unwrap()
            .iter()
            .any(|site| { site["file"] == "src/append.ts" && site["kind"] == "unanalyzable" }),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_preserves_legacy_low_effort_annotation_member_report() {
    let root = fixture("held-review");
    let (_, legacy) = check(&root, &["--config", "legacy-low.yml"]);
    let (status, ratchet) = check(&root, &["--config", "ratchet-low.yml"]);
    assert_eq!(status, 1, "{ratchet}");
    for field in ["unprovenMemberQuerySites", "unprovenMemberQuerySql"] {
        assert_eq!(ratchet.get(field), legacy.get(field), "{ratchet}");
    }
    assert_eq!(
        ratchet["baselineRatchet"]["counts"]["unproven-query"]["new"], 1,
        "{ratchet}"
    );
}

#[test]
fn baseline_ratchet_preserves_advisory_from_directory_skipped_during_refresh() {
    let fixture = super::super::saved_fixture::materialize_path(&fixture("held-review"));
    let root = fixture.path();
    let baseline = root.join("advisory-baseline.json");
    let (status, initial) = check(root, &["--config", "advisory.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"]["advisory:no-empty-or-comments-only-files"]
            ["baselined"],
        1,
        "{initial}"
    );
    let contents = fs::read(&baseline).unwrap();
    let (status, refreshed) = check(
        root,
        &["--config", "advisory-skipped.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(fs::read(&baseline).unwrap(), contents);
    fs::remove_file(root.join("skipped/comment.ts")).unwrap();
    let (status, resolved) = check(root, &["--config", "advisory.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{resolved}");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&baseline).unwrap()).unwrap()["entries"],
        json!([])
    );
}

#[test]
fn baseline_ratchet_counts_local_and_imported_advisory_calls_together() {
    let root =
        super::super::saved_fixture::materialize_path(&fixture("shape-policy-helper-owners"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    fs::copy(
        root.path().join("replacement/helper.ts"),
        root.path().join("src/helper.ts"),
    )
    .unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"]["new"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
}

#[test]
fn baseline_ratchet_fingerprints_member_variants_and_interpolated_initializers() {
    for name in ["low-interpolation", "member-variants"] {
        let fixture = super::super::saved_fixture::materialize_path(&fixture("held-review"));
        let root = fixture.path();
        let config = format!("{name}.yml");
        let (status, initial) = check(root, &["--config", &config, "--write-baseline"]);
        assert_eq!(status, 0, "{initial}");
        assert_eq!(
            initial["baselineRatchet"]["counts"]["unproven-query"]["baselined"], 1,
            "{initial}"
        );
        fs::copy(
            root.join(format!("replacement/{name}.ts")),
            root.join(format!("src/{name}.ts")),
        )
        .unwrap();
        let (status, report) = check(root, &["--config", &config]);
        assert_eq!(status, 1, "{report}");
        assert_eq!(
            report["baselineRatchet"]["counts"]["unproven-query"]["new"], 1,
            "{report}"
        );
        assert_eq!(
            report["baselineRatchet"]["counts"]["unproven-query"]["stale"], 1,
            "{report}"
        );
    }
}

#[test]
fn baseline_ratchet_preserves_gap_from_an_independent_profile_consumer() {
    let root = fixture("held-review");
    let (status, report) = check(&root, &["--config", "offset-overlap.yml"]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"]["new"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["exempted"], json!([]), "{report}");
}

#[test]
fn baseline_ratchet_preserves_undeclared_executor_diagnostics() {
    let (status, report) = check(&fixture("held-review"), &["--config", "undeclared.yml"]);
    assert_eq!(status, 1, "{report}");
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("undeclared executor type")
        }),
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["unproven-query"]["new"], 1,
        "{report}"
    );
}

#[test]
fn baseline_ratchet_respects_native_lock_and_catalog_scopes() {
    let fixture = super::super::saved_fixture::materialize_path(&fixture("native-rule-scopes"));
    let root = fixture.path();
    let baseline = root.join("empty-baseline.json");
    fs::remove_file(&baseline).unwrap();
    let (status, initial) = check(
        root,
        &["--config", "lock-selection.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{initial}");
    let sites = initial["baselineRatchet"]["baselined"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{initial}");
    assert_eq!(sites[0]["file"], "offset/selected.sql", "{initial}");
    let before = fs::read(&baseline).unwrap();
    let (status, refreshed) = check(root, &["--config", "catalog-only.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(
        refreshed["baselineRatchet"]["baselined"],
        json!([]),
        "{refreshed}"
    );
    assert_eq!(
        refreshed["baselineRatchet"]["new"],
        json!([]),
        "{refreshed}"
    );
    assert_eq!(fs::read(&baseline).unwrap(), before);
}

#[test]
fn member_evidence_check_json_snapshot() {
    let root = fixture("member-evidence");
    crate::check_json_snapshot::assert_saved_fixture(
        "baseline_member_evidence",
        &[
            ("low", root.clone(), root.join(".no-mistakes.yml")),
            ("max", root.clone(), root.join("max.yml")),
        ],
    );
}

#[test]
fn unresolved_member_refresh_keeps_unmatched_allowances() {
    for name in ["member-evidence", "member-boundary"] {
        assert_unresolved_refresh(name);
    }
}

fn assert_unresolved_refresh(name: &str) {
    let root = crate::saved_fixture::materialize_path(&fixture(name));
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{report}");
    let baseline = &report["baselineRatchet"];
    assert_eq!(baseline["baselined"][0]["line"], 3, "{report}");
    assert_eq!(baseline["new"][0]["line"], 4);
    assert!(baseline["new"][0]["message"]
        .as_str()
        .unwrap()
        .contains("retained"));
    assert_eq!(baseline["stale"], json!([]));
    let saved: Value =
        serde_json::from_slice(&fs::read(root.path().join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(
        saved["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["count"].as_u64().unwrap())
            .sum::<u64>(),
        2
    );
}

#[test]
fn opaque_member_arguments_keep_existing_allowances_on_refresh() {
    let root = crate::saved_fixture::materialize_path(&fixture("opaque-member"));
    let path = root.path().join(".no-mistakes-baseline.json");
    let before: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{report}");
    let baseline = &report["baselineRatchet"];
    let lines: Vec<_> = baseline["new"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| site["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [2, 3, 4, 6, 7, 11, 13], "{report}");
    assert_eq!(baseline["stale"], json!([]));
    let after: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(after, before);
}

#[test]
fn member_allowances_survive_refresh_and_retention_warnings_are_advisory() {
    for name in ["legacy-member", "allowed-opaque"] {
        let root = crate::saved_fixture::materialize_path(&fixture(name));
        let path = root.path().join(".no-mistakes-baseline.json");
        let before: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for args in [&[][..], &["--write-baseline"][..]] {
            let (status, report) = check(root.path(), args);
            assert_eq!(status, 0, "{name}: {report}");
            let baseline = &report["baselineRatchet"];
            assert_eq!(
                baseline["baselined"].as_array().unwrap().len(),
                1,
                "{report}"
            );
            assert_eq!(baseline["new"], json!([]));
            assert_eq!(baseline["stale"], json!([]));
            if name == "allowed-opaque" {
                assert!(report["warnings"][0].as_str().unwrap().contains("retained"));
            }
        }
        let after: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(after, before, "{name}");
    }
}

#[test]
fn member_object_populated_after_initialization_keeps_allowances() {
    let root = crate::saved_fixture::materialize_path(&fixture("mutated-member"));
    let path = root.path().join(".no-mistakes-baseline.json");
    let before: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{report}");
    let baseline = &report["baselineRatchet"];
    assert_eq!(baseline["new"][0]["line"], 3, "{report}");
    assert_eq!(baseline["stale"], json!([]));
    let after: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(after, before);
}

#[test]
fn local_builder_check_json_snapshot() {
    let root = fixture("local-builder");
    crate::check_json_snapshot::assert_saved_fixture(
        "baseline_local_builder",
        &[
            ("low", root.clone(), root.join(".no-mistakes.yml")),
            ("max", root.clone(), root.join("max.yml")),
        ],
    );
}

#[test]
fn unresolved_builders_and_imports_keep_allowances_on_refresh() {
    for (name, config, lines) in [
        ("local-builder", ".no-mistakes.yml", &[2][..]),
        ("local-builder", "max.yml", &[2][..]),
        ("member-evidence", "max.yml", &[3, 4, 5][..]),
    ] {
        let root = crate::saved_fixture::materialize_path(&fixture(name));
        let path = root.path().join(".no-mistakes-baseline.json");
        let before = fs::read(&path).unwrap();
        let (_, report) = check(root.path(), &["--config", config, "--write-baseline"]);
        for line in lines {
            assert!(
                report["baselineRatchet"]["new"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|site| {
                        site["file"] == "src/use.ts"
                            && site["line"] == *line
                            && site["message"]
                                .as_str()
                                .is_some_and(|text| text.contains("retained"))
                    }),
                "{report}"
            );
        }
        assert_eq!(report["baselineRatchet"]["stale"], json!([]));
        assert_eq!(fs::read(path).unwrap(), before);
    }
}

#[test]
fn member_boundary_check_json_snapshot() {
    let root = fixture("member-boundary");
    let cases = [
        ("narrow", root.clone(), root.join(".no-mistakes.yml")),
        ("wide", root.clone(), root.join("wide.yml")),
    ];
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "baseline_member_boundary",
        &cases,
        &[],
        &[],
    );
    let narrow = &reports["narrow"]["report"]["baselineRatchet"];
    let wide = &reports["wide"]["report"]["baselineRatchet"];
    assert_eq!(narrow["baselined"], wide["baselined"]);
    assert_eq!(narrow["baselined"][0]["line"], 3);
    assert_eq!(narrow["new"].as_array().unwrap().len(), 1);
    assert_eq!(narrow["new"][0]["line"], 4);
    assert_eq!(wide["new"][0], narrow["new"][0]);
    assert_eq!(wide["new"][1]["file"], "src/shared/values.ts");
}

#[test]
fn mixed_conditional_members_keep_only_uncertain_files_on_refresh() {
    let saved = fixture("mixed-conditional");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_mixed_conditional",
        &[("conditional", saved.clone(), PathBuf::new())],
        &[],
        &[],
    );
    let stale = &reports["conditional"]["report"]["baselineRatchet"]["stale"];
    let files = |sites: &Value| {
        sites
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(files(stale), ["src/alias.ts", "src/static.ts"]);

    let root = crate::saved_fixture::materialize_path(&saved);
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{report}");
    let path = root.path().join(".no-mistakes-baseline.json");
    let refreshed: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(
        files(&refreshed["entries"]),
        [
            "src/mixed.ts",
            "src/mutated.ts",
            "src/nested.ts",
            "src/parameter.ts",
            "src/static.ts",
            "src/static.ts"
        ]
    );
}
