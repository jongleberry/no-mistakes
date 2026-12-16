use super::*;

#[test]
fn baseline_ratchet_preserves_directives_skipped_after_suppressed_vitest_gap() {
    let original = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/partial-vitest-parity");
    let saved = super::super::saved_fixture::materialize_path(&original);
    let root = saved.path();
    let config = root.join("vitest.config.ts");
    let baseline = root.join("baseline.json");
    fs::copy(root.join("known-config.txt"), &config).unwrap();
    let args = ["--config", "baseline.yml"];
    let write = ["--config", "baseline.yml", "--write-baseline"];
    let (status, initial) = check(root, &write);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:unused-disable-directive";
    assert_eq!(initial["baselineRatchet"]["counts"][kind]["baselined"], 1);
    let before = fs::read(&baseline).unwrap();

    fs::copy(original.join("vitest.config.ts"), &config).unwrap();
    for command in [&args[..], &write[..]] {
        let (status, skipped) = check(root, command);
        assert_eq!(status, 0, "{skipped}");
        assert_eq!(skipped["baselineRatchet"]["stale"], json!([]));
        assert_eq!(fs::read(&baseline).unwrap(), before);
    }
}

#[test]
fn baseline_ratchet_preserves_sql_allowances_in_skipped_directories() {
    let saved = super::super::saved_fixture::materialize_path(&fixture("producer-coverage"));
    let root = saved.path();
    let (status, initial) = check(root, &["--config", "sql.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert!(
        initial["baselineRatchet"]["baselined"]
            .as_array()
            .unwrap()
            .iter()
            .any(|site| { site["kind"] == "unanalyzable" && site["file"] == "db/broken.sql" }),
        "{initial}"
    );
    let path = root.join("native-baseline.json");
    let before = fs::read(&path).unwrap();
    let (status, skipped) = check(root, &["--config", "sql-skipped.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{skipped}");
    assert_eq!(skipped["baselineRatchet"]["stale"], json!([]), "{skipped}");
    assert_eq!(fs::read(path).unwrap(), before);
    let (status, restored) = check(root, &["--config", "sql.yml"]);
    assert_eq!(status, 0, "{restored}");
}

#[test]
fn baseline_ratchet_keeps_annotation_effort_allowances_separate() {
    for (first, second) in [
        ("annotation-max.yml", "annotation-low.yml"),
        ("annotation-low.yml", "annotation-max.yml"),
    ] {
        let saved = super::super::saved_fixture::materialize_path(&fixture("producer-coverage"));
        let root = saved.path();
        let (status, initial) = check(root, &["--config", first, "--write-baseline"]);
        assert_eq!(status, 0, "{first}: {initial}");
        assert!(
            !initial["baselineRatchet"]["baselined"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{initial}"
        );
        let path = root.join("annotation-baseline.json");
        let before = fs::read(&path).unwrap();
        fs::remove_file(root.join("src/annotation.ts")).unwrap();
        let (status, refreshed) = check(root, &["--config", second, "--write-baseline"]);
        assert_eq!(status, 0, "{second}: {refreshed}");
        assert_eq!(
            refreshed["baselineRatchet"]["stale"],
            json!([]),
            "{refreshed}"
        );
        assert_eq!(fs::read(path).unwrap(), before);
    }
}

#[test]
fn baseline_ratchet_preserves_columnless_insert_diagnostics() {
    let (status, report) = check(
        &fixture("producer-coverage"),
        &["--config", "columnless.yml"],
    );
    assert_eq!(status, 1, "{report}");
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("column order is unknown")
        }),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_refresh_prunes_resolved_producer_advisories() {
    for (config, excluded, file, replacement, kind) in [
        (
            "catalog.yml",
            None,
            "schema.json",
            "replacement/schema.json",
            "advisory:postgres-table-shape",
        ),
        (
            "directive.yml",
            Some("directive-excluded.yml"),
            "src/directive.ts",
            "replacement/directive.ts",
            "advisory:unused-disable-directive",
        ),
        (
            "queue.yml",
            Some("queue-excluded.yml"),
            "usage.ts",
            "replacement/usage.ts",
            "advisory:queues-check",
        ),
    ] {
        let saved = super::super::saved_fixture::materialize_path(&fixture("producer-coverage"));
        let root = saved.path();
        let (status, initial) = check(root, &["--config", config, "--write-baseline"]);
        assert_eq!(status, 0, "{config}: {initial}");
        assert_eq!(
            initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
            "{config}: {initial}"
        );
        if let Some(excluded) = excluded {
            let (status, skipped) = check(root, &["--config", excluded, "--write-baseline"]);
            assert_eq!(status, 0, "{excluded}: {skipped}");
            let (status, covered) = check(root, &["--config", config]);
            assert_eq!(status, 0, "{config}: {covered}");
            assert_eq!(
                covered["baselineRatchet"]["counts"][kind]["baselined"], 1,
                "{covered}"
            );
        }
        fs::copy(root.join(replacement), root.join(file)).unwrap();
        let (status, updated) = check(root, &["--config", config, "--write-baseline"]);
        assert_eq!(status, 0, "{config}: {updated}");
        let path = root.join(updated["baselineRatchet"]["baselineFile"].as_str().unwrap());
        let document: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(
            document["entries"]
                .as_array()
                .unwrap()
                .iter()
                .all(|entry| { entry["kind"] != kind }),
            "{config}: {document}"
        );
        fs::copy(fixture("producer-coverage").join(file), root.join(file)).unwrap();
        let (status, recurred) = check(root, &["--config", config]);
        assert_eq!(status, 1, "{config}: {recurred}");
        assert_eq!(
            recurred["baselineRatchet"]["counts"][kind]["new"], 1,
            "{config}: {recurred}"
        );
    }
}

#[test]
fn baseline_ratchet_refresh_prunes_deleted_advisory_sources_in_scope() {
    for (config, excluded, file, kind) in [
        (
            "directive.yml",
            "directive-excluded.yml",
            "src/directive.ts",
            "advisory:unused-disable-directive",
        ),
        (
            "queue.yml",
            "queue-excluded.yml",
            "usage.ts",
            "advisory:queues-check",
        ),
    ] {
        let saved = super::super::saved_fixture::materialize_path(&fixture("producer-coverage"));
        let root = saved.path();
        let (status, initial) = check(root, &["--config", config, "--write-baseline"]);
        assert_eq!(status, 0, "{initial}");
        let path = root.join(initial["baselineRatchet"]["baselineFile"].as_str().unwrap());
        let before = fs::read(&path).unwrap();
        fs::remove_file(root.join(file)).unwrap();
        let (status, skipped) = check(root, &["--config", excluded, "--write-baseline"]);
        if kind == "advisory:queues-check" {
            // Deleting the producer also leaves the alternate config's allowPaths unused.
            assert_eq!(status, 1, "{skipped}");
            assert_eq!(skipped["advisories"][0]["rule"], "unused-allow-entry");
            assert_eq!(skipped["advisories"][0]["target"], file);
            assert_eq!(
                skipped["baselineRatchet"]["counts"]["advisory:unused-allow-entry"]["new"], 1,
                "{skipped}"
            );
        } else {
            assert_eq!(status, 0, "{skipped}");
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        let (status, stale) = check(root, &["--config", config]);
        assert_eq!(status, 1, "{stale}");
        assert_eq!(
            stale["baselineRatchet"]["counts"][kind]["stale"], 1,
            "{stale}"
        );
        let (status, updated) = check(root, &["--config", config, "--write-baseline"]);
        assert_eq!(status, 0, "{updated}");
        fs::copy(fixture("producer-coverage").join(file), root.join(file)).unwrap();
        let (status, recurred) = check(root, &["--config", config]);
        assert_eq!(status, 1, "{recurred}");
        assert_eq!(
            recurred["baselineRatchet"]["counts"][kind]["new"], 1,
            "{recurred}"
        );
    }
}

#[test]
fn baseline_ratchet_preserves_directive_allowance_when_its_rule_is_skipped() {
    let saved = super::super::saved_fixture::materialize_path(&fixture("producer-coverage"));
    let root = saved.path();
    let config = ["--config", "directive.yml"];
    let (status, initial) = check(root, &[config[0], config[1], "--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"]["advisory:unused-disable-directive"]["baselined"], 1,
        "{initial}"
    );
    let (status, skipped) = check(
        root,
        &[
            config[0],
            config[1],
            "--skip",
            "no-empty-or-comments-only-files",
        ],
    );
    assert_eq!(status, 0, "{skipped}");
    assert_eq!(
        skipped["skippedRules"][0]["rule"], "no-empty-or-comments-only-files",
        "{skipped}"
    );
    assert_eq!(skipped["baselineRatchet"]["stale"], json!([]), "{skipped}");
}

#[test]
fn baseline_ratchet_prunes_removed_unused_allow_entries() {
    let original = fixture("unused-allow");
    let saved = super::super::saved_fixture::materialize_path(&original);
    let root = saved.path();
    let kind = "advisory:unused-allow-entry";
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );
    let config = root.join(".no-mistakes.yml");
    fs::copy(root.join("resolved.yml"), &config).unwrap();
    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    assert_eq!(
        stale["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{stale}"
    );
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    fs::copy(original.join(".no-mistakes.yml"), &config).unwrap();
    let (status, restored) = check(root, &[]);
    assert_eq!(status, 1, "{restored}");
    assert_eq!(
        restored["baselineRatchet"]["counts"][kind]["new"], 1,
        "{restored}"
    );
}

#[test]
fn queue_allow_paths_baseline_requires_complete_audit_after_removal() {
    let original = fixture("queue-allow");
    let saved = super::super::saved_fixture::materialize_path(&original);
    let root = saved.path();
    let kind = "advisory:unused-allow-entry";
    let (status, initial) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(initial["baselineRatchet"]["counts"][kind]["baselined"], 2);
    // A second config shares the baseline but cannot retire the first config's entries.
    let (status, other) = check(root, &["--config", "resolved.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{other}");
    let (status, preserved) = check(root, &[]);
    assert_eq!(status, 0, "{preserved}");
    assert_eq!(preserved["baselineRatchet"]["counts"][kind]["baselined"], 2);
    let config = root.join(".no-mistakes.yml");
    fs::copy(root.join("resolved.yml"), &config).unwrap();
    let (status, skipped) = check(root, &["--skip", "test-no-retries"]);
    assert_eq!(status, 0, "{skipped}");
    assert_eq!(skipped["baselineRatchet"]["stale"], json!([]));
    let (status, stale) = check(root, &[]);
    assert_eq!(status, 1, "{stale}");
    assert_eq!(stale["baselineRatchet"]["counts"][kind]["stale"], 2);
    let (status, refreshed) = check(root, &["--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    fs::copy(original.join(".no-mistakes.yml"), &config).unwrap();
    let (status, restored) = check(root, &[]);
    assert_eq!(status, 1, "{restored}");
    assert_eq!(restored["baselineRatchet"]["counts"][kind]["new"], 2);
}
