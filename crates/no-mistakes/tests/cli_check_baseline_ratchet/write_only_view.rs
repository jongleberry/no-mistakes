#[test]
fn write_only_baseline_escapes_rendered_text_and_preserves_matching() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "possibly-surviving-view",
    );
    let root = super::saved_fixture::materialize_path(&root);
    let args = ["--config", "baseline.yml", "--lock-timeout", "0"];
    for (format, escaped) in [
        ("human", r"retained\u{23}#[literal]\u{3a}:name"),
        ("md", r"retained\\u{23}\#\[literal\]\\u{3a}\:name"),
    ] {
        let output = invoke(root.path(), format, &args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let pending = stdout
            .lines()
            .find(|line| line.starts_with("New advisory:postgres-table-shape"))
            .unwrap();
        assert!(pending.contains(escaped), "{pending}");
        assert!(
            !pending.contains("##[") && !pending.contains("::"),
            "{pending}"
        );
    }

    let (_, report) = check(root.path(), &args);
    let pending = &report["baselineRatchet"]["new"][0];
    let original = pending["message"].as_str().unwrap();
    assert!(original.contains("retained##[literal]::name"), "{report}");
    assert_eq!(pending["fingerprint"], "a3b67fd1d7413c68ce2406bc633393a6");

    fs::remove_file(root.path().join("write-only-baseline.json")).unwrap();
    let initialized = invoke(
        root.path(),
        "md",
        &[
            "--config",
            "baseline.yml",
            "--lock-timeout",
            "0",
            "--write-baseline",
        ],
    );
    assert_eq!(initialized.status.code(), Some(0), "{initialized:?}");
    assert!(
        String::from_utf8_lossy(&initialized.stdout)
            .contains("Updated check baseline write-only-baseline.json"),
        "{initialized:?}"
    );
    let (status, report) = check(root.path(), &args);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["new"], json!([]));
    assert_eq!(report["baselineRatchet"]["baselined"][0], *pending);
}

#[test]
fn quoted_view_gap_check_json_snapshot() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "quoted-view-gaps",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "quoted_view_gap_identity",
        &[("gaps", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["gaps"]["report"];
    let sites = report["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(sites.len(), 2);
    assert_ne!(sites[0]["fingerprint"], sites[1]["fingerprint"]);
    assert!(report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .all(|gap| gap["target"].is_null()));
}

#[test]
fn native_view_baseline_migrates_only_unambiguous_statement_entries() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "system-view-recovery",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "native_view_gap_baseline",
        &["native", "shared"].map(|case| {
            (
                case,
                root.clone(),
                root.join(format!("{case}-baseline.yml")),
            )
        }),
        &[],
        &[],
    );
    let single = &reports["native"]["report"]["baselineRatchet"];
    assert_eq!(single["new"], json!([]));
    assert_eq!(
        single["baselined"][0]["fingerprint"],
        "eb061ad18e5f7a2f3c32d33e71e0ee65"
    );
    let shared = &reports["shared"]["report"]["baselineRatchet"];
    assert_eq!(shared["baselined"], json!([]));
    let pending = shared["new"].as_array().unwrap();
    assert_eq!(pending.len(), 2);
    assert_ne!(pending[0]["fingerprint"], pending[1]["fingerprint"]);
}
