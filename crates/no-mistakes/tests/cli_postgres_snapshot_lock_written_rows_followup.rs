use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "postgres-lock-written-rows-only";

#[test]
fn postgres_caller_options_followup_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "caller-options-followup");
    let report = assert_saved_fixture_report(
        "postgres_caller_options_followup",
        &[
            (
                "with_options",
                root.clone(),
                rules_path(RULE, "configs", "caller-options-followup.yml"),
            ),
            (
                "without_options",
                root,
                rules_path(RULE, "configs", "caller-options-followup-no-options.yml"),
            ),
        ],
        &[],
        &[],
    );
    let findings = report["with_options"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(!findings
        .iter()
        .any(|finding| finding["file"] == "src/called.ts"));
    assert!(findings
        .iter()
        .any(|finding| finding["file"] == "src/reassigned.ts"
            && finding["line"] == 8
            && finding["target"] == "unanalyzable"
            && finding["sourceLine"] == "await lockReassigned({ query: tx });"));
    for label in ["with_options", "without_options"] {
        let findings = report[label]["report"]["rules"].as_array().unwrap();
        for line in [8, 12] {
            assert!(
                findings
                    .iter()
                    .any(|finding| finding["file"] == "src/mixed-direct.ts"
                        && finding["line"] == line
                        && finding["target"] == "unanalyzable"),
                "{label}: {findings:?}"
            );
        }
        assert!(!findings
            .iter()
            .any(|finding| finding["file"] == "src/mixed-direct.ts"
                && [3, 7, 13].contains(&finding["line"].as_u64().unwrap())));
        for (file, line) in [
            ("src/uncalled.ts", 3),
            ("src/uncalled.ts", 6),
            ("src/uncalled.ts", 9),
            ("src/anonymous.ts", 3),
            ("src/exported.ts", 3),
        ] {
            assert!(
                findings.iter().any(|finding| finding["file"] == file
                    && finding["line"] == line
                    && finding["target"] == "row-lock-outside-transaction"),
                "{label}: {findings:?}"
            );
        }
    }
}

#[test]
fn postgres_caller_options_binding_parity_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "caller-options-followup");
    let report = assert_saved_fixture_report(
        "postgres_caller_options_binding_parity",
        &[
            (
                "with_options",
                root.clone(),
                rules_path(RULE, "configs", "caller-options-binding.yml"),
            ),
            (
                "without_options",
                root,
                rules_path(RULE, "configs", "caller-options-binding-no-options.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["with_options"], report["without_options"]);
    let findings = report["with_options"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["file"], "src/binding.ts");
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "row-lock-outside-transaction");
}

#[test]
fn issue_4768_check_json_snapshot() {
    let rule_cases = [
        (RULE, "statement-locks"),
        ("postgres-lock-inventory", "reason-marker"),
    ];
    let cases = rule_cases.map(|(rule, name)| {
        let root = rules_path(rule, "fixture", name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    let reports = assert_saved_fixture_report("postgres_lock_checks_4768", &cases, &[], &[]);
    let checks = reports["statement-locks"]["report"]["rules"]
        .as_array()
        .unwrap();
    for (check, count) in [
        ("redundant-subquery-lock", 9),
        ("prelock-to-read-prior-value", 6),
        ("guard-exists-lock", 30),
        ("row-lock-in-trigger-function", 4),
        ("annotation-claims-lock", 6),
    ] {
        assert_eq!(
            checks
                .iter()
                .filter(|finding| finding["target"] == check)
                .count(),
            count,
            "{check}: {checks:?}"
        );
    }
    let inventory = reports["reason-marker"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(
        inventory
            .iter()
            .filter(|finding| finding["target"] == "missing-reason-comment")
            .count(),
        4,
        "{inventory:?}"
    );
}

#[test]
fn issue_4768_rejects_invalid_reason_marker_options() {
    let root = rules_path("postgres-lock-inventory", "fixture", "reason-marker");
    for (config, expected) in [
        (
            "window-without-marker.yml",
            "reasonCommentWindow requires requireReasonComment",
        ),
        (
            "multiline-marker.yml",
            "requireReasonComment must be a nonempty single-line marker",
        ),
    ] {
        let result = no_mistakes::postgres_lock_inventory::run(
            &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
                root: root.clone(),
                config: Some(config.into()),
                write_baseline: false,
            },
        );
        let error = result.expect_err("invalid marker options must be rejected");
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}
