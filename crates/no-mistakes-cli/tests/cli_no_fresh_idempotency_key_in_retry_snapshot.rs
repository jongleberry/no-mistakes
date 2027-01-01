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
    assert!(
        findings.len() >= 10,
        "expected >= 10 definite findings, got {}: {findings:?}",
        findings.len()
    );
    assert!(
        advisories.len() >= 5,
        "expected >= 5 unanalyzable advisories, got {}: {advisories:?}",
        advisories.len()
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
