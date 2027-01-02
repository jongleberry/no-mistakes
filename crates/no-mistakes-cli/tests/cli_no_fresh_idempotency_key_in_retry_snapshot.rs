use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "no-fresh-idempotency-key-in-retry";

#[test]
fn check_json_snapshot_retry_idempotency() {
    let reports = assert_saved_fixture_report(
        "no_fresh_idempotency_key_in_retry",
        &[
            (
                "paths",
                rules_path(RULE, "review", "."),
                rules_path(RULE, "configs", "review.yml"),
            ),
            (
                "review",
                rules_path(RULE, "review", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "configured",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "unanalyzable_report",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-report.yml"),
            ),
            (
                "unanalyzable_ignore",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-ignore.yml"),
            ),
            (
                "parse_error",
                rules_path(RULE, "parse-error", "."),
                rules_path(RULE, "configs", "parse-error.yml"),
            ),
            (
                "default_off",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "default-off.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(
        reports["parse_error"]["report"]["rules"][0]["file"],
        "valid.ts"
    );
    assert_eq!(
        reports["parse_error"]["report"]["incomplete"][0]["file"],
        "broken.ts"
    );
    let configured = &reports["configured"];
    assert_eq!(configured["exitCode"], 1);
    let findings = configured["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 7);
    assert!(findings.iter().all(|finding| finding["rule"] == RULE));
    assert_eq!(
        configured["report"]["advisories"].as_array().unwrap().len(),
        5
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["default_off"]["exitCode"], 0);
    assert_eq!(
        reports["default_off"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn retry_idempotency_invalid_configs_exit_2() {
    for config in [
        "invalid-export.yml",
        "invalid-null.yml",
        "invalid-empty-retries.yml",
        "invalid-missing-keys.yml",
        "invalid-producer.yml",
        "invalid-unknown-option.yml",
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--lock-timeout", "0", "--root"])
            .arg(rules_path(RULE, "fixture", "."))
            .arg("--config")
            .arg(rules_path(RULE, "configs", config))
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(2),
            "{config}: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn retry_idempotency_extended_fixtures_cover_all_paths() {
    let run = |config: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--lock-timeout", "0", "--root"])
            .arg(rules_path(RULE, "extended", "."))
            .arg("--config")
            .arg(rules_path(RULE, "configs", config))
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "{config}: stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };

    let advised = run("check.yml");
    assert_eq!(advised["warnings"], serde_json::json!([]));
    let findings = advised["rules"].as_array().unwrap();
    let advisories = advised["advisories"].as_array().unwrap();
    assert!(
        findings.iter().all(|item| item["rule"] == RULE),
        "{findings:?}"
    );
    assert!(
        advisories
            .iter()
            .all(|item| item["rule"] == RULE && item["target"] == "unanalyzable"),
        "{advisories:?}"
    );
    let lines = |items: &[serde_json::Value]| {
        items
            .iter()
            .map(|item| {
                assert_eq!(item["file"], "flows.ts");
                item["line"].as_u64().unwrap()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines(findings),
        [27, 55, 57, 62, 67, 68, 98, 103, 109, 115, 117, 128, 131, 136]
    );
    assert_eq!(
        lines(advisories),
        [31, 59, 65, 66, 83, 98, 102, 113, 116, 140, 143, 146, 151, 163]
    );
    let advisory_msgs: Vec<&str> = advisories
        .iter()
        .filter_map(|item| item["message"].as_str())
        .collect();
    for expected in [
        "dynamic header key",
        "depth",
        "passed by reference",
        "retry",
    ] {
        assert!(
            advisory_msgs.iter().any(|msg| msg.contains(expected)),
            "missing advisory matching `{expected}` in {advisory_msgs:?}"
        );
    }

    let reported = run("unanalyzable-report.yml");
    assert_eq!(reported["advisories"], serde_json::json!([]));
    assert_eq!(
        reported["rules"].as_array().unwrap().len(),
        findings.len() + advisories.len()
    );
}

#[test]
fn retry_idempotency_review_sites_and_storage() {
    let reports = assert_saved_fixture_report(
        "retry_idempotency_visitor",
        &[(
            "visitor",
            rules_path(RULE, "visitor", "."),
            rules_path(RULE, "configs", "visitor.yml"),
        )],
        &[],
        &[],
    );
    let report = &reports["visitor"]["report"];
    let mut actual = std::collections::BTreeMap::new();
    for kind in ["rules", "advisories"] {
        for item in report[kind].as_array().unwrap() {
            assert_eq!(item["rule"], RULE);
            assert_eq!(item["target"] == "unanalyzable", kind == "advisories");
            actual
                .entry((kind, item["file"].as_str().unwrap()))
                .or_insert_with(Vec::new)
                .push(item["line"].as_u64().unwrap());
        }
    }
    for lines in actual.values_mut() {
        lines.sort_unstable();
    }
    assert_eq!(
        actual,
        std::collections::BTreeMap::from([
            (
                ("rules", "sites.tsx"),
                vec![8, 13, 18, 22, 24, 25, 27, 29, 30, 31]
            ),
            (
                ("rules", "storage.ts"),
                vec![11, 15, 21, 25, 35, 43, 60, 67, 75, 81, 94, 104, 113, 121, 127, 136]
            ),
            (("advisories", "storage.ts"), vec![23, 31, 50, 54, 88, 132]),
            (("rules", "guards.ts"), vec![18, 66]),
            (
                ("advisories", "guards.ts"),
                vec![12, 22, 26, 27, 28, 33, 37, 42, 55, 56, 61]
            ),
            (("rules", "values.ts"), vec![4, 5, 30, 36]),
            (
                ("advisories", "values.ts"),
                vec![10, 14, 18, 22, 26, 32, 35, 37, 38, 39, 40, 43, 47, 49, 50, 51, 52, 55]
            ),
            (
                ("rules", "initializers.ts"),
                vec![5, 6, 7, 8, 10, 14, 36, 39]
            ),
            (("advisories", "initializers.ts"), vec![18, 30, 32, 37]),
            (("advisories", "imports.ts"), vec![6, 7, 8, 9]),
            (
                ("rules", "defaults.ts"),
                vec![7, 10, 18, 22, 32, 33, 45, 46, 51]
            ),
            (("advisories", "defaults.ts"), vec![26, 30, 41]),
            (("rules", "cycle.ts"), vec![5, 6, 7]),
            (("advisories", "cycle.ts"), vec![11, 12]),
            (("rules", "reverse.ts"), vec![3]),
            (("advisories", "wiring.ts"), vec![9, 14, 17, 18]),
            (("rules", "uncertain.ts"), vec![13, 27]),
            (
                ("advisories", "uncertain.ts"),
                vec![11, 12, 15, 17, 20, 23, 30, 31]
            ),
            (("rules", "stars.ts"), vec![7, 8, 14]),
            (("advisories", "stars.ts"), vec![9, 10, 15]),
        ])
    );
}

#[test]
fn retry_idempotency_standalone_collects_enabled_facts() {
    let root = rules_path(RULE, "fixture", ".");
    let config = rules_path(RULE, "configs", "check.yml");
    let findings =
        no_mistakes_core::codebase::rules::run_check(&root, Some(&config), None).unwrap();
    assert!(findings
        .iter()
        .any(|item| item.file == "direct-field.ts" && item.rule == RULE));
}

#[test]
fn retry_idempotency_key_values() {
    assert_saved_fixture_report(
        "retry_idempotency_key_values",
        &[(
            "key_values",
            rules_path(RULE, "key-values", "."),
            rules_path(RULE, "configs", "check.yml"),
        )],
        &[],
        &[],
    );
}
