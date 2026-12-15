#[test]
fn baseline_ratchet_path_and_text_formats_show_failing_sites() {
    let root = fixture("current");
    for format in ["paths", "human", "md"] {
        let output = invoke(&root, format, &[]);
        assert_eq!(output.status.code(), Some(1));
        let out = String::from_utf8(output.stdout).unwrap();
        assert!(out.contains("src/orders.ts:11"), "{out}");
        if format != "paths" {
            assert!(out.contains("New unanalyzable at"), "{out}");
            assert!(out.contains("Stale unproven-query in"), "{out}");
        }
    }
    let fixture = super::saved_fixture::materialize_path(&fixture("initial"));
    let output = invoke(fixture.path(), "human", &["--write-baseline"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout)
        .contains("Updated check baseline .no-mistakes/.baseline.json"));
}

#[test]
fn baseline_ratchet_refresh_preserves_disabled_sql_profiles() {
    let fixture = super::saved_fixture::materialize_path(&fixture("profile-coverage"));
    let root = fixture.path();
    let (_, initialized) = check(root, &["--write-baseline"]);
    let baseline = &initialized["baselineRatchet"];
    for kind in ["unanalyzable", "unproven-query"] {
        assert_eq!(baseline["counts"][kind]["baselined"], 2, "{baseline}");
    }

    fs::remove_file(root.join("src/first.ts")).unwrap();
    let args = ["--config", "first-only.yml"];
    let (status, report) = check(root, &args);
    assert_eq!(status, 1, "{report}");
    let stale = report["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 2, "{report}");
    assert!(
        stale.iter().all(|entry| entry["file"] == "src/first.ts"),
        "{report}"
    );

    let (status, report) = check(root, &[args[0], args[1], "--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let (status, report) = check(root, &[]);
    assert_eq!(status, 0, "{report}");
    for kind in ["unanalyzable", "unproven-query"] {
        assert_eq!(
            report["baselineRatchet"]["counts"][kind]["baselined"], 1,
            "{report}"
        );
    }
}

#[test]
fn baseline_ratchet_records_lock_ordering_parse_failures_once() {
    let root = fixture("lock-only");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_lock_ordering",
        &[
            ("ratchet", root.clone(), PathBuf::new()),
            ("legacy", root.clone(), root.join("legacy.yml")),
        ],
        &[],
        &[],
    );
    let ratchet = &reports["ratchet"]["report"];
    assert_eq!(ratchet["rules"], json!([]), "{ratchet}");
    let pending = ratchet["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(pending.len(), 1, "{ratchet}");
    assert_eq!(pending[0]["kind"], "unanalyzable", "{ratchet}");
    assert_eq!(pending[0]["line"], 3, "{ratchet}");
    let legacy = &reports["legacy"]["report"];
    assert_eq!(legacy["rules"][0]["target"], "unparseable", "{legacy}");
}

#[test]
fn baseline_ratchet_advisory_identity_ignores_the_line_directive() {
    let root = fixture("advisory-format");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_advisory_format",
        &[("advisory", root, PathBuf::new())],
        &[],
        &[],
    );
    let baseline = &reports["advisory"]["report"]["baselineRatchet"];
    let new = &baseline["new"][0];
    let exempt = &baseline["exempted"][0];
    assert_eq!(new["line"], 1, "{baseline}");
    assert_eq!(exempt["line"], 2, "{baseline}");
    assert_eq!(new["fingerprint"], exempt["fingerprint"], "{baseline}");
}

#[test]
fn baseline_ratchet_prunes_resolved_catalog_advisory() {
    let root = super::saved_fixture::materialize_path(&fixture("catalog-advisory"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:postgres-redundant-index";
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );

    let catalog = root.path().join("schema.json");
    fs::copy(root.path().join("resolved.json"), &catalog).unwrap();
    let (status, report) = check(root.path(), &["--config", "without-advice.yml"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");

    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"][0]["file"], "schema.json");

    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let baseline: Value =
        serde_json::from_slice(&fs::read(root.path().join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(baseline["entries"], json!([]));

    fs::copy(fixture("catalog-advisory").join("schema.json"), &catalog).unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["new"], 1,
        "{report}"
    );
}

#[test]
fn baseline_ratchet_preserves_deferred_shapes_and_prunes_resolved_tables() {
    let root = super::saved_fixture::materialize_path(&fixture("deferred-table-shape"));
    let path = root.path().join("baseline.json");
    let seed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert!(report["warnings"][0].as_str().unwrap().contains("schema.sql:1"));
    let updated: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(updated["entries"], json!([seed["entries"][1]]));
}

#[test]
fn baseline_ratchet_prunes_resolved_shapes_despite_excluded_deferral() {
    let root = super::saved_fixture::materialize_path(&fixture("excluded-table-shape"));
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let bytes = fs::read(root.path().join("baseline.json")).unwrap();
    let updated: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(updated["entries"], json!([]));
}
