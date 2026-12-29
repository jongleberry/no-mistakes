use std::path::PathBuf;
use std::process::Command;

fn fixture_base() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-rate-limit-error-delay")
}

#[test]
fn queue_rate_limit_error_delay_check_json_snapshot() {
    let base = fixture_base();
    let root = base.join("fixture");
    let configs = base.join("configs");
    let glide_mq_root = base.join("glide-mq-worker-rate-limit/fixture");
    let cycles_root = base.join("cycles");
    let assign_escapes_root = base.join("assign-escapes");
    let budget = base.join("budget");
    let followups_root = base.join("followups");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_rate_limit_error_delay",
        &[
            (
                "relative-only",
                base.join("relative-only"),
                configs.join("report.yml"),
            ),
            ("budget", budget.clone(), budget.join(".no-mistakes.yml")),
            ("default-off", root.clone(), configs.join("default-off.yml")),
            ("advise", root.clone(), configs.join("advise.yml")),
            ("report", root.clone(), configs.join("report.yml")),
            ("ignore", root.clone(), configs.join("ignore.yml")),
            (
                "assign-escapes",
                assign_escapes_root.clone(),
                assign_escapes_root.join(".no-mistakes.yml"),
            ),
            (
                "cycles",
                cycles_root.clone(),
                cycles_root.join(".no-mistakes.yml"),
            ),
            (
                "followups",
                followups_root.clone(),
                followups_root.join(".no-mistakes.yml"),
            ),
            (
                "glide-mq-worker-rate-limit",
                glide_mq_root.clone(),
                glide_mq_root.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );

    let relative = &reports["relative-only"];
    assert_eq!(relative["exitCode"], 1);
    let findings = relative["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], "src/violations.ts");
    assert_eq!(findings[0]["line"], 2);
    assert_eq!(
        findings[0]["target"],
        "./src/custom-error#ProviderRateLimitError"
    );

    assert_eq!(reports["default-off"]["exitCode"], 0);
    assert_eq!(
        reports["default-off"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["default-off"]["report"]["advisories"],
        serde_json::json!([])
    );

    assert_eq!(reports["advise"]["exitCode"], 1);
    let advise_rules = reports["advise"]["report"]["rules"].as_array().unwrap();
    let advise_advisories = reports["advise"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert!(!advise_rules.is_empty());
    assert!(!advise_advisories.is_empty());
    assert!(advise_rules.iter().all(|row| {
        let file = row["file"].as_str().unwrap_or("");
        file == "src/violations.ts"
    }));
    assert!(advise_advisories
        .iter()
        .all(|row| { row["file"] == "src/unanalyzable.ts" && row["target"] == "unanalyzable" }));
    for line in [13, 17, 24, 30, 39, 248, 252, 258, 264, 268] {
        assert!(advise_advisories.iter().any(|row| row["line"] == line));
    }

    assert_eq!(reports["report"]["exitCode"], 1);
    assert_eq!(
        reports["report"]["report"]["advisories"],
        serde_json::json!([])
    );
    let report_rules = reports["report"]["report"]["rules"].as_array().unwrap();
    assert_eq!(
        report_rules.len(),
        advise_rules.len() + advise_advisories.len()
    );

    assert_eq!(reports["ignore"]["exitCode"], 1);
    assert_eq!(
        reports["ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["ignore"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        advise_rules.len()
    );

    assert_eq!(reports["assign-escapes"]["exitCode"], 0);
    let escape_advisories = reports["assign-escapes"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(escape_advisories.len(), 5, "{escape_advisories:?}");
    assert_eq!(
        reports["assign-escapes"]["report"]["rules"],
        serde_json::json!([])
    );

    assert_eq!(reports["cycles"]["exitCode"], 0);
    let cycle_advisories = reports["cycles"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(cycle_advisories.len(), 3);
    assert!(cycle_advisories
        .iter()
        .all(|row| row["target"] == "unanalyzable"));

    assert_eq!(reports["glide-mq-worker-rate-limit"]["exitCode"], 1);
    let gmq_rules = reports["glide-mq-worker-rate-limit"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(gmq_rules.len(), 3, "{gmq_rules:?}");
    assert!(gmq_rules.iter().all(|row| row["file"] == "src/invalid.ts"));

    assert_eq!(reports["followups"]["exitCode"], 1);
    let followup_rules = reports["followups"]["report"]["rules"].as_array().unwrap();
    let followup_advisories = reports["followups"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(followup_rules.len(), 6, "{followup_rules:?}");
    assert_eq!(followup_advisories.len(), 7, "{followup_advisories:?}");
    assert!(followup_advisories
        .iter()
        .all(|row| row["target"] == "unanalyzable"));
}

#[test]
fn queue_rate_limit_error_delay_invalid_config_exits_2() {
    let base = fixture_base();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "check",
            "--root",
            base.join("fixture").to_str().unwrap(),
            "--config",
            base.join("configs/invalid-empty.yml").to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("queue-rate-limit-error-delay") && stderr.contains("options.targets"),
        "{stderr}"
    );
}
