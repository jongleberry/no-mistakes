use super::super::check_json_snapshot::rules_path;

fn check_report(root: &std::path::Path, config: &str) -> serde_json::Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "check", "--root"])
        .arg(root)
        .args(["--config", config, "--format", "json"])
        .output()
        .unwrap();
    assert_ne!(
        output.status.code(),
        Some(2),
        "{config}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn tuples(entries: &serde_json::Value) -> Vec<(String, u64, String)> {
    let mut out: Vec<_> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["line"].as_u64().unwrap(),
                f["target"]
                    .as_str()
                    .or_else(|| f["queryCause"].as_str())
                    .unwrap()
                    .to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn postgres_lock_reason_copied_options_refresh_and_twins() {
    let root = rules_path("postgres-lock-reason", "fixture", "copied-options-refresh");
    let expected_inv = vec![
        ("src/twins.mts".to_owned(), 17, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 26, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 36, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 46, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 57, "opaque-sql-tail".to_owned()),
        ("src/twins.mts".to_owned(), 57, "opaque-sql-tail".to_owned()),
        ("src/twins.mts".to_owned(), 65, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 73, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 81, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 92, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 101, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 116, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 154, "for-update".to_owned()),
        ("src/twins.mts".to_owned(), 155, "for-update".to_owned()),
        ("src/twins.mts".to_owned(), 163, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 165, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 175, "unanalyzable".to_owned()),
        ("src/twins.mts".to_owned(), 176, "unanalyzable".to_owned()),
    ];
    let expected_reason: Vec<_> = [
        142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 163, 165, 176, 181,
    ]
    .into_iter()
    .map(|line| ("src/twins.mts".to_owned(), line, "unanalyzable".to_owned()))
    .collect();

    let inv = check_report(&root, "inventory.yml");
    let spans: Vec<_> = inv["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["line"] == 57)
        .map(|row| row["querySpan"].clone())
        .collect();
    assert_eq!(
        spans,
        [
            serde_json::json!([1742, 1792]),
            serde_json::json!([1765, 1772])
        ]
    );
    assert_eq!(tuples(&inv["rules"]), expected_inv, "{inv:#?}");
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");

    let advise = check_report(&root, ".no-mistakes.yml");
    assert!(
        advise["rules"].as_array().unwrap().is_empty(),
        "{advise:#?}"
    );
    assert_eq!(
        tuples(&advise["advisories"]),
        expected_reason,
        "{advise:#?}"
    );

    let report = check_report(&root, "report.yml");
    assert_eq!(tuples(&report["rules"]), expected_reason, "{report:#?}");
    assert!(
        report["advisories"].as_array().unwrap().is_empty(),
        "{report:#?}"
    );
}
