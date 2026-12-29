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

fn finding_tuples(entries: &serde_json::Value) -> Vec<(String, u64, String)> {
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
fn query_after_helper_reads_fixed_sql_and_locks_for_both_rules() {
    let root = rules_path("postgres-lock-inventory", "fixture", "query-after-helper");
    let inv = check_report(&root, ".no-mistakes.yml");
    assert_eq!(
        finding_tuples(&inv["rules"]),
        [("src/items.ts".to_owned(), 19, "for-update".to_owned())]
    );
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");

    let reason = check_report(&root, "lock-reason.yml");
    assert_eq!(
        finding_tuples(&reason["rules"]),
        [("src/items.ts".to_owned(), 19, "for-update".to_owned())]
    );
    assert!(
        reason["advisories"].as_array().unwrap().is_empty(),
        "{reason:#?}"
    );
}

#[test]
fn query_after_helper_forms_keep_clean_locks_and_mutating_or_opaque_gaps() {
    let root = rules_path("postgres-lock-inventory", "fixture", "query-after-helper");
    let inv = check_report(&root, "forms.yml");
    let expected_locks = [30, 37, 44, 57, 76, 91, 149];
    let expected_gaps = [
        23, 66, 67, 82, 84, 104, 105, 111, 112, 118, 119, 129, 138, 141, 148, 155, 156, 162, 167,
        168, 174,
    ];
    let mut expected_inv: Vec<_> = expected_locks
        .into_iter()
        .map(|line| ("src/forms.ts".to_owned(), line, "for-update".to_owned()))
        .chain(
            expected_gaps
                .into_iter()
                .map(|line| ("src/forms.ts".to_owned(), line, "unanalyzable".to_owned())),
        )
        .collect();
    expected_inv.sort();
    assert_eq!(finding_tuples(&inv["rules"]), expected_inv, "{inv:#?}");
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");

    let reason = check_report(&root, "forms-lock-reason.yml");
    let lock_lines: Vec<u64> = finding_tuples(&reason["rules"])
        .into_iter()
        .map(|(_, line, target)| {
            assert_eq!(target, "for-update");
            line
        })
        .collect();
    assert_eq!(lock_lines, expected_locks, "{reason:#?}");
    let advisory_lines: Vec<u64> = finding_tuples(&reason["advisories"])
        .into_iter()
        .map(|(_, line, target)| {
            assert_eq!(target, "unanalyzable");
            line
        })
        .collect();
    assert_eq!(
        advisory_lines,
        vec![66, 84, 105, 111, 112, 118, 119, 129, 138, 141, 148, 156, 161, 162, 167, 168, 174],
        "{reason:#?}"
    );
}

#[test]
fn query_after_helper_edges_keep_loop_renewals_and_flag_escapes() {
    let root = rules_path("postgres-lock-inventory", "fixture", "query-after-helper");
    let inv = check_report(&root, "edge-forms.yml");
    let expected_locks = [29, 47, 56, 144, 151, 179, 188, 194, 200];
    let expected_gaps = [
        38, 66, 88, 101, 107, 113, 119, 125, 131, 137, 157, 159, 165, 166, 171, 172, 208, 210, 222,
        231, 232, 241, 243,
    ];
    let mut expected_inv: Vec<_> = expected_locks
        .into_iter()
        .map(|line| ("src/edges.ts".to_owned(), line, "for-update".to_owned()))
        .chain(
            expected_gaps
                .into_iter()
                .map(|line| ("src/edges.ts".to_owned(), line, "unanalyzable".to_owned())),
        )
        .collect();
    expected_inv.sort();
    assert_eq!(finding_tuples(&inv["rules"]), expected_inv, "{inv:#?}");
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");

    let reason = check_report(&root, "edge-forms-lock-reason.yml");
    let lock_lines: Vec<u64> = finding_tuples(&reason["rules"])
        .into_iter()
        .map(|(_, line, target)| {
            assert_eq!(target, "for-update");
            line
        })
        .collect();
    assert_eq!(lock_lines, expected_locks, "{reason:#?}");
    let advisory_lines: Vec<u64> = finding_tuples(&reason["advisories"])
        .into_iter()
        .map(|(_, line, target)| {
            assert_eq!(target, "unanalyzable");
            line
        })
        .collect();
    assert_eq!(
        advisory_lines,
        vec![
            38, 66, 88, 101, 107, 113, 119, 125, 131, 137, 157, 159, 165, 166, 171, 172, 208, 210,
            222, 232, 241, 243,
        ],
        "{reason:#?}"
    );
}

#[test]
fn query_after_helper_nested_and_spread_options_keep_clean_quiet_and_opaque_gaps() {
    let root = rules_path("postgres-lock-inventory", "fixture", "query-after-helper");
    let expected = [
        (
            "src/nested_options.ts".to_owned(),
            20,
            "unanalyzable".to_owned(),
        ),
        (
            "src/nested_options.ts".to_owned(),
            42,
            "unanalyzable".to_owned(),
        ),
    ];
    let inv = check_report(&root, "nested-options.yml");
    assert_eq!(finding_tuples(&inv["rules"]), expected, "{inv:#?}");
    assert!(inv["advisories"].as_array().unwrap().is_empty(), "{inv:#?}");

    let reason = check_report(&root, "nested-options-lock-reason.yml");
    assert!(
        reason["rules"].as_array().unwrap().is_empty(),
        "{reason:#?}"
    );
    assert_eq!(
        finding_tuples(&reason["advisories"]),
        expected,
        "{reason:#?}"
    );
}

#[test]
fn guarded_executor_requires_a_read_only_body_before_the_property_copy() {
    let root = rules_path("postgres-lock-inventory", "fixture", "guarded-executor");
    let report = check_report(&root, ".no-mistakes.yml");
    assert_eq!(
        finding_tuples(&report["rules"]),
        [("src/stamp.ts".to_owned(), 9, "for-update".to_owned())]
    );
    let controls = check_report(&root, "controls.yml");
    let mut findings = finding_tuples(&controls["rules"]);
    let stamp = findings.split_off(3);
    assert_eq!(
        findings,
        [17, 23, 35].map(|line| (
            "controls/constructors.ts".to_owned(),
            line,
            "unanalyzable".to_owned()
        ))
    );
    let expected = [
        (19, "for-update"),
        (25, "unanalyzable"),
        (31, "unanalyzable"),
        (37, "for-update"),
        (43, "unanalyzable"),
        (49, "unanalyzable"),
        (55, "unanalyzable"),
        (62, "unanalyzable"),
        (71, "for-update"),
        (77, "unanalyzable"),
        (85, "unanalyzable"),
    ];
    assert_eq!(
        stamp,
        expected.map(|(line, target)| ("controls/stamp.ts".to_owned(), line, target.to_owned()))
    );
}

#[test]
fn deferred_fragment_holders() {
    let root = rules_path("postgres-lock-inventory", "fixture", "deferred-holders");
    super::super::check_json_snapshot::assert_saved_fixture(
        "deferred_fragment_holders",
        &[("deferred-holders", root.clone(), root.join("check.yml"))],
    );
}
