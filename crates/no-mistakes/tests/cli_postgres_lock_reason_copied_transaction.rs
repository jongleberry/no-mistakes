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
                f["target"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn postgres_lock_reason_copied_transaction_forms_and_twins() {
    let root = rules_path("postgres-lock-reason", "fixture", "copied-transaction");
    let expected_rules = vec![
        (
            "src/library-sql.mts".to_owned(),
            63,
            "for-update".to_owned(),
        ),
        ("src/value-uses.mts".to_owned(), 62, "for-update".to_owned()),
        (
            "src/value-uses.mts".to_owned(),
            106,
            "for-update".to_owned(),
        ),
    ];
    let expected_advisories = vec![
        (
            "src/copied-options.mts".to_owned(),
            53,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            59,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            65,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            74,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            81,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            91,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            96,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            101,
            "unanalyzable".to_owned(),
        ),
        (
            "src/library-sql.mts".to_owned(),
            70,
            "unanalyzable".to_owned(),
        ),
        (
            "src/library-sql.mts".to_owned(),
            75,
            "unanalyzable".to_owned(),
        ),
        (
            "src/library-sql.mts".to_owned(),
            82,
            "unanalyzable".to_owned(),
        ),
        (
            "src/recursive.mts".to_owned(),
            25,
            "unanalyzable".to_owned(),
        ),
        (
            "src/recursive.mts".to_owned(),
            38,
            "unanalyzable".to_owned(),
        ),
        (
            "src/recursive.mts".to_owned(),
            52,
            "unanalyzable".to_owned(),
        ),
        (
            "src/shadowed-map.mts".to_owned(),
            11,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            72,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            78,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            84,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            89,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            94,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            99,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            115,
            "unanalyzable".to_owned(),
        ),
    ];

    let advise = check_report(&root, ".no-mistakes.yml");
    assert_eq!(tuples(&advise["rules"]), expected_rules, "{advise:#?}");
    assert_eq!(
        tuples(&advise["advisories"]),
        expected_advisories,
        "{advise:#?}"
    );

    let report = check_report(&root, "report.yml");
    let mut expected_all = expected_rules;
    expected_all.extend(expected_advisories);
    expected_all.sort();
    assert_eq!(tuples(&report["rules"]), expected_all, "{report:#?}");
    assert!(
        report["advisories"].as_array().unwrap().is_empty(),
        "{report:#?}"
    );

    let inv = check_report(&root, "inventory.yml");
    let expected_inv = vec![
        (
            "src/copied-options.mts".to_owned(),
            53,
            "for-update".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            59,
            "for-update".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            65,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            74,
            "unanalyzable".to_owned(),
        ),
        (
            "src/copied-options.mts".to_owned(),
            81,
            "unanalyzable".to_owned(),
        ),
        ("src/helpers.mts".to_owned(), 69, "unanalyzable".to_owned()),
        ("src/helpers.mts".to_owned(), 78, "unanalyzable".to_owned()),
        ("src/helpers.mts".to_owned(), 78, "unanalyzable".to_owned()),
        (
            "src/library-sql.mts".to_owned(),
            42,
            "for-update".to_owned(),
        ),
        (
            "src/library-sql.mts".to_owned(),
            63,
            "for-update".to_owned(),
        ),
        (
            "src/library-sql.mts".to_owned(),
            82,
            "unanalyzable".to_owned(),
        ),
        ("src/recursive.mts".to_owned(), 10, "for-update".to_owned()),
        ("src/recursive.mts".to_owned(), 25, "for-update".to_owned()),
        ("src/recursive.mts".to_owned(), 38, "for-update".to_owned()),
        ("src/recursive.mts".to_owned(), 52, "for-update".to_owned()),
        ("src/recursive.mts".to_owned(), 52, "for-update".to_owned()),
        (
            "src/shadowed-map.mts".to_owned(),
            6,
            "unanalyzable".to_owned(),
        ),
        ("src/value-uses.mts".to_owned(), 62, "for-update".to_owned()),
        (
            "src/value-uses.mts".to_owned(),
            72,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            78,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            84,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            89,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            94,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            99,
            "unanalyzable".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            106,
            "for-update".to_owned(),
        ),
        (
            "src/value-uses.mts".to_owned(),
            115,
            "unanalyzable".to_owned(),
        ),
    ];
    assert_eq!(tuples(&inv["rules"]), expected_inv, "{inv:#?}");
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");
}
