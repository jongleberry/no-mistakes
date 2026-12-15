use serde_json::Value;

fn cases() -> Vec<(&'static str, std::path::PathBuf, std::path::PathBuf)> {
    [
        "require-only",
        "both-import-and-require",
        "import-only",
        "vi-import-actual",
        "escaped-reexport-and-require",
    ]
    .into_iter()
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path(
            "test-no-live-repository-scan",
            "dual-export-require",
            name,
        );
        (name, root.clone(), root.join(".no-mistakes.yml"))
    })
    .collect()
}

fn advisory_files(report: &Value, name: &str) -> Vec<(String, String)> {
    report[name]["report"]["advisories"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|advisory| {
            (
                advisory["file"].as_str().unwrap_or("").to_string(),
                advisory["message"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

#[test]
fn dual_export_require_check_json_snapshot() {
    let cases = cases();
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_dual_export_require",
        &cases,
        &[],
        &[],
    );

    let require_only = advisory_files(&report, "require-only");
    assert_eq!(require_only.len(), 1, "{require_only:?}");
    assert_eq!(require_only[0].0, "packages/scanner/cjs.cts");
    assert!(
        require_only[0].1.contains("consumer.mts:1") && require_only[0].1.contains("require()"),
        "{:?}",
        require_only[0].1
    );

    let both = advisory_files(&report, "both-import-and-require");
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(
        both.iter()
            .any(|(file, msg)| file == "packages/scanner/cjs.cts" && msg.contains("require()")),
        "{both:?}"
    );
    assert!(
        both.iter()
            .any(|(file, msg)| file == "packages/scanner/esm.mts"
                && msg.contains("namespace import")),
        "{both:?}"
    );

    let import_only = advisory_files(&report, "import-only");
    assert_eq!(import_only.len(), 1, "{import_only:?}");
    assert_eq!(import_only[0].0, "packages/scanner/esm.mts");
    assert!(
        import_only[0].1.contains("namespace import"),
        "{:?}",
        import_only[0].1
    );

    let vi_import_actual = advisory_files(&report, "vi-import-actual");
    assert_eq!(vi_import_actual.len(), 1, "{vi_import_actual:?}");
    assert_eq!(vi_import_actual[0].0, "packages/scanner/esm.mts");

    let escaped = advisory_files(&report, "escaped-reexport-and-require");
    assert_eq!(escaped.len(), 2, "{escaped:?}");
    assert!(
        escaped
            .iter()
            .any(|(file, msg)| file == "packages/scanner/cjs.cts" && msg.contains("require()")),
        "{escaped:?}"
    );
    assert!(
        escaped
            .iter()
            .any(|(file, _)| file == "packages/scanner/impl.mts"),
        "{escaped:?}"
    );
}
