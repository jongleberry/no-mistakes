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
    assert_eq!(pending["fingerprint"], "28cfb2b75acb6e2687c771b1bc6404e7");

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
