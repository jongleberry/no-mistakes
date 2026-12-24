use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

fn findings(report: &serde_json::Value) -> Vec<(String, u64, String)> {
    let mut found: Vec<_> = report["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    found.sort();
    found
}

const SIBLING_FINDINGS: [u64; 9] = [5, 24, 39, 50, 75, 94, 113, 132, 151];

#[test]
fn rust_sqlx_lock_reason_wrapped_statements_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx-wrapped");
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_wrapped",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Every `_reasoned` layout has its comment above (or trailing) a wrapped
    // statement; only the `_bare` twins are reported.
    assert_eq!(
        findings(&report["reasons"]),
        [
            ("src/wrapped.rs".into(), 12, "for-update".into()),
            ("src/wrapped.rs".into(), 28, "helper".into()),
            ("src/wrapped.rs".into(), 43, "helper".into()),
            ("src/wrapped.rs".into(), 56, "for-update".into()),
            ("src/wrapped.rs".into(), 71, "helper".into()),
        ]
    );
}

#[test]
fn rust_sqlx_conflict_ordering_honors_comment_directive_snapshot() {
    let root = rules_path(
        "postgres-conflict-ordering",
        "fixture",
        "rust-sqlx-directive",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_conflict_directive",
        &[("conflicts", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // The directive comment suppresses `documented` (line 3) only.
    let lines: Vec<u64> = findings(&report["conflicts"]).iter().map(|f| f.1).collect();
    assert_eq!(lines, [8]);
}

#[test]
fn rust_sqlx_lock_reason_stops_at_nested_block_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx-blocks");
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_blocks",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Only the body lock has a reason in each layout: the header lock is
    // reported and the body lock (lines 5, 15, 23, 31, 39, 48, 61) stays clean.
    // `header_with_reason` (line 70) is documented above its `for`.
    assert_eq!(
        findings(&report["reasons"]),
        [
            ("src/blocks.rs".into(), 2, "for-update".into()),
            ("src/blocks.rs".into(), 13, "for-update".into()),
            ("src/blocks.rs".into(), 21, "for-update".into()),
            ("src/blocks.rs".into(), 29, "for-update".into()),
            ("src/blocks.rs".into(), 37, "for-update".into()),
            ("src/blocks.rs".into(), 46, "helper".into()),
            ("src/blocks.rs".into(), 56, "helper".into()),
        ]
    );
}

#[test]
fn rust_sqlx_lock_reason_ends_at_the_enclosing_sibling_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx-siblings");
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_siblings",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Only the lock before the documented sibling is reported in each
    // `*_reported` function; every `*_clean` twin, the macro and the
    // statement-level reasons stay quiet.
    assert_eq!(
        findings(&report["reasons"]),
        SIBLING_FINDINGS.map(|line| ("src/siblings.rs".into(), line, "helper".into()))
    );
}

#[test]
fn rust_sqlx_lock_reason_matches_raw_identifier_helpers_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx-raw");
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_raw",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // `r#lock_account_row` is the configured `lock_account_row`: the three
    // bare spellings and the plain call are reported, the reasoned ones are not.
    assert_eq!(
        findings(&report["reasons"]),
        [
            ("src/raw.rs".into(), 2, "helper".into()),
            ("src/raw.rs".into(), 13, "helper".into()),
            ("src/raw.rs".into(), 24, "helper".into()),
            ("src/raw.rs".into(), 29, "helper".into()),
        ]
    );
}

#[test]
fn rust_sqlx_lock_reason_honors_reasons_around_the_separator_snapshot() {
    let root = rules_path(
        "postgres-lock-reason",
        "fixture",
        "rust-sqlx-reason-positions",
    );
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_reason_positions",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // A reason before the comma, between `}` and `else`, or after the
    // statement when no later sibling holds a lock is accepted. Reported: the
    // reason after the comma (58), and the earlier lock when a trailing reason
    // follows two locks (90, 96).
    assert_eq!(
        findings(&report["reasons"]),
        [58, 90, 96].map(|line| ("src/positions.rs".into(), line, "helper".into()))
    );
}

/// Every sibling shape holds two same-line locks: `first`, then `second`. Each
/// has five functions (reason on only the first, only the last, above the
/// statement, trailing it, and none) at lines 4, 9, 15, 20 and 25.
const SIBLING_SHAPES: [(&str, &str, &str); 12] = [
    ("match_arms", "helper", "for-update"),
    ("if_else", "helper", "for-update"),
    ("tuple", "helper", "for-update"),
    ("array", "helper", "for-update"),
    ("call_arguments", "helper", "for-update"),
    ("method_arguments", "helper", "for-update"),
    ("closure_arguments", "helper", "for-update"),
    ("struct_fields", "helper", "for-update"),
    ("try_join", "for-update", "for-share"),
    ("join", "for-update", "for-share"),
    ("vec", "for-update", "for-share"),
    ("select", "for-update", "for-share"),
];

#[test]
fn rust_sqlx_lock_reason_needs_a_reason_for_each_sibling_snapshot() {
    let root = rules_path(
        "postgres-lock-reason",
        "fixture",
        "rust-sqlx-sibling-reasons",
    );
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_sibling_reasons",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut expected = Vec::new();
    for (shape, first, second) in SIBLING_SHAPES {
        let file = format!("src/{shape}.rs");
        // Only the first has a reason: the second is reported. Only the last
        // has one, or the reason trails the statement: the first is reported.
        // A reason above covers both. With none, both are reported.
        for (line, targets) in [
            (4, vec![second]),
            (9, vec![first]),
            (20, vec![first]),
            (25, vec![first, second]),
        ] {
            for target in targets {
                expected.push((file.clone(), line, target.to_owned()));
            }
        }
    }
    expected.sort();
    assert_eq!(findings(&report["reasons"]), expected);
}

#[test]
fn ordering_directive_binding_snapshot() {
    for rule in ["postgres-lock-ordering", "postgres-conflict-ordering"] {
        for language in ["rs", "ts"] {
            let name = format!("directive-binding-{language}");
            let root = rules_path(rule, "fixture", &name);
            let report = assert_saved_fixture_report(
                &format!("{rule}-{name}").replace('-', "_"),
                &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
                &[],
                &["--include-sql-verdicts"],
            );
            let lines: Vec<_> = findings(&report["ordering"])
                .into_iter()
                .map(|(_, line, _)| line)
                .collect();
            let shift = u64::from(language == "ts");
            assert_eq!(
                lines,
                [4, 7, 10, 20, 25, 29, 32, 38].map(|line| line + shift)
            );
        }
    }
}

// Every builder in `waived.ts` has a marker above the statement that writes its
// SQL. In `reported.ts` a marker covers other SQL, or only a part of it.
#[test]
fn ordering_directive_builders_snapshot() {
    for rule in ["postgres-lock-ordering", "postgres-conflict-ordering"] {
        let root = rules_path(rule, "fixture", "directive-builders-ts");
        let report = assert_saved_fixture_report(
            &format!("{rule}-directive-builders-ts").replace('-', "_"),
            &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
            &[],
            &["--include-sql-verdicts"],
        );
        let mut found: Vec<_> = findings(&report["ordering"])
            .into_iter()
            .map(|(file, line, _)| (file, line))
            .collect();
        // The constant tail on line 45 is a gap for this rule only.
        found.retain(|(file, line)| (file.as_str(), *line) != ("src/reported.ts", 45));
        let expected = [9, 15, 26, 33, 34, 38, 53, 60, 64, 69, 74]
            .map(|line| ("src/reported.ts".to_owned(), line));
        assert_eq!(found, expected, "{rule}");
    }
}

// Each source except local, recovered and unrelated exercises above, inline,
// inside, trailing, blank gap and intervening comment, in that order. Keep
// sibling calls on distinct lines.
#[test]
fn ordering_statement_waivers_snapshot() {
    let expected: &[(&str, &[u64])] = &[
        ("src/array.ts", &[7, 14, 21, 27, 36, 37, 46]),
        ("src/assigned.ts", &[28]),
        ("src/awaited.ts", &[23]),
        ("src/callback.ts", &[6, 12, 24, 32, 40]),
        ("src/chain.ts", &[31]),
        ("src/closure.ts", &[6, 11, 21, 28, 35]),
        ("src/exported.ts", &[19]),
        ("src/field.ts", &[28]),
        ("src/local.ts", &[]),
        ("src/nested.ts", &[6, 12, 18, 24, 31, 32, 40]),
        ("src/plain.ts", &[23]),
        ("src/recovered.ts", &[6]),
        ("src/returned.ts", &[32]),
        ("src/unrelated.ts", &[5, 6]),
        ("src/array.rs", &[5, 12, 19, 25, 34, 35, 44]),
        ("src/assigned.rs", &[26]),
        ("src/awaited.rs", &[21]),
        ("src/callback.rs", &[4, 10, 22, 30, 38]),
        ("src/chain.rs", &[33]),
        ("src/closure.rs", &[4, 9, 19, 26, 33]),
        ("src/deferred.rs", &[30]),
        ("src/exported.rs", &[26]),
        ("src/field.rs", &[30]),
        ("src/local.rs", &[]),
        ("src/nested.rs", &[4, 10, 16, 22, 29, 30, 38]),
        ("src/plain.rs", &[21]),
        ("src/returned.rs", &[30]),
    ];
    for rule in ["postgres-lock-ordering", "postgres-conflict-ordering"] {
        for lang in ["rs", "ts"] {
            let name = format!("directive-statements-{lang}");
            let root = rules_path(rule, "fixture", &name);
            let report = assert_saved_fixture_report(
                &format!("{rule}-{name}").replace('-', "_"),
                &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
                &[],
                &[],
            );
            let found = findings(&report["ordering"]);
            for &(file, lines) in expected.iter().filter(|(file, _)| file.ends_with(lang)) {
                let actual: Vec<_> = found
                    .iter()
                    .filter(|(path, ..)| path == file)
                    .map(|(_, line, _)| *line)
                    .collect();
                assert_eq!(actual, lines, "{rule}: {file}");
            }
        }
    }
}

#[test]
fn ordering_deferred_await_waivers_snapshot() {
    for (rule, violation, unanalyzable) in [
        ("postgres-lock-ordering", "lock-ordering", "unanalyzable"),
        (
            "postgres-conflict-ordering",
            "missing-canonical-order",
            "unanalyzable-sql",
        ),
    ] {
        let root = rules_path(rule, "fixture", "directive-deferred-rs");
        let report = assert_saved_fixture_report(
            &format!("{rule}_directive_deferred_rs").replace('-', "_"),
            &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
            &[],
            &["--include-sql-verdicts"],
        );
        let mut expected = Vec::new();
        for (file, lines) in [
            ("src/locals.rs", &[18_u64, 42, 49, 56, 58, 65, 83][..]),
            ("src/builders_and_clones.rs", &[26, 62, 69][..]),
            (
                "src/helpers_and_forwarding.rs",
                &[12, 16, 21, 23, 52, 72, 76, 84, 88, 102][..],
            ),
            (
                "src/same_statement.rs",
                &[5, 12, 18, 27, 36, 43, 55, 60, 70, 71][..],
            ),
        ] {
            for &line in lines {
                expected.push((file.to_owned(), line, violation.to_owned()));
            }
        }
        expected.push((
            "src/builders_and_clones.rs".to_owned(),
            20,
            unanalyzable.to_owned(),
        ));
        expected.sort();
        assert_eq!(findings(&report["ordering"]), expected, "{rule}");

        let verdicts = report["ordering"]["report"]["sqlVerdicts"]
            .as_array()
            .unwrap();
        assert_eq!(verdicts.len(), 61, "{rule}");
        let count = |status: &str, evidence: Option<&str>| {
            verdicts
                .iter()
                .filter(|v| {
                    v["status"].as_str() == Some(status) && v["evidence"].as_str() == evidence
                })
                .count()
        };
        assert_eq!(
            count("proven-clear", Some("policy-exemption")),
            29,
            "{rule}"
        );
        assert_eq!(count("proven-clear", Some("exact")), 1, "{rule}");
        assert_eq!(count("violation", Some("exact")), 30, "{rule}");
        assert_eq!(count("abstain", None), 1, "{rule}");
    }
}

#[test]
fn ordering_control_header_waivers_snapshot() {
    let ts_files: &[(&str, &[u64])] = &[
        (
            "src/headers.ts",
            &[4, 9, 24, 29, 44, 49, 64, 69, 84, 89, 104, 111],
        ),
        ("src/with.ts", &[4, 9, 22]),
        (
            "src/branches_and_unbraced.ts",
            &[
                7, 12, 14, 31, 41, 47, 54, 64, 87, 95, 116, 118, 124, 126, 128, 130,
            ],
        ),
    ];
    let rs_files: &[(&str, &[u64])] = &[
        (
            "src/headers.rs",
            &[2, 7, 22, 27, 42, 47, 62, 67, 82, 87, 102, 110, 128, 133],
        ),
        (
            "src/branches_and_callbacks.rs",
            &[2, 12, 18, 25, 32, 42, 64, 70, 78, 98, 111],
        ),
    ];
    for (rule, violation) in [
        ("postgres-lock-ordering", "lock-ordering"),
        ("postgres-conflict-ordering", "missing-canonical-order"),
    ] {
        for (lang, expected_files, (total, waived, violations)) in [
            ("ts", ts_files, (55_usize, 23_usize, 31_usize)),
            ("rs", rs_files, (48_usize, 22_usize, 25_usize)),
        ] {
            let fixture = format!("directive-control-{lang}");
            let root = rules_path(rule, "fixture", &fixture);
            let report = assert_saved_fixture_report(
                &format!("{rule}_{fixture}").replace('-', "_"),
                &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
                &[],
                &["--include-sql-verdicts"],
            );
            let mut expected = Vec::new();
            for &(file, lines) in expected_files {
                for &line in lines {
                    expected.push((file.to_owned(), line, violation.to_owned()));
                }
            }
            expected.sort();
            assert_eq!(findings(&report["ordering"]), expected, "{rule} ({lang})");

            let verdicts = report["ordering"]["report"]["sqlVerdicts"]
                .as_array()
                .unwrap();
            assert_eq!(verdicts.len(), total, "{rule} ({lang})");
            let count = |status: &str, evidence: Option<&str>| {
                verdicts
                    .iter()
                    .filter(|v| {
                        v["status"].as_str() == Some(status) && v["evidence"].as_str() == evidence
                    })
                    .count()
            };
            assert_eq!(
                count("proven-clear", Some("policy-exemption")),
                waived,
                "{rule} ({lang})"
            );
            assert_eq!(count("proven-clear", Some("exact")), 1, "{rule} ({lang})");
            assert_eq!(
                count("violation", Some("exact")),
                violations,
                "{rule} ({lang})"
            );
        }
    }
}
