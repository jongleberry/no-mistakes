use super::check_json_snapshot::assert_saved_fixture;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn entry_message_is_shown_before_the_generated_text() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/rule-entry-message/fixture");
    let mut cases = [
        "shared",
        "without",
        "blank",
        "advisory",
        "per-scope",
        "excluded",
        "projects",
        "overlapping",
        "one-silent",
        "disabled-entry",
        "option-message",
        "no-findings",
        "no-findings-without",
        "prefix-match",
        "prefix-match-overlapping",
        "self-prefixed",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))))
    .to_vec();
    // The rule's text names a placeholder until the migration file is known.
    let comments = root.join("../../../rules/postgres-required-comments");
    cases.push((
        "migration-file",
        comments.join("fixture/fail"),
        comments.join("configs/entry-message.yml"),
    ));
    assert_saved_fixture("rule_entry_message", &cases);
}

/// The baseline was written before the message was added to the generated text.
#[test]
fn entry_message_keeps_existing_baseline_entries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/entry-message");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("rule_entry_message_baseline", &[("saved", root, config)]);
}

#[test]
fn unsupported_rules_reject_entry_message_with_exit_2() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/rule-entry-message/fixture");
    let path = root.join("rejected.yml");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "--jobs", "1", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&path)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    let expected_rejected = BTreeSet::from([
        "assert-no-fetch",
        "http-call-static-paths",
        "http-route-static-paths",
        "queue-dashboard-reachability",
        "route-consistency",
    ]);
    for id in &expected_rejected {
        assert!(
            stderr.contains(&format!("rule `{id}` does not support `message`")),
            "missing rejection for {id}: {stderr}"
        );
    }
}

#[test]
fn self_prefixing_rules_format_punctuated_entry_message() {
    let rules_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (rule, fixture, config) in [
        (
            "postgres-held-client-imported-calls",
            "fixture/native-go",
            "configs/entry-message.yml",
        ),
        (
            "postgres-held-client-imported-calls",
            "fixture/native-sqlx",
            "configs/entry-message.yml",
        ),
        (
            "postgres-held-client-imported-calls",
            "fixture/same-file-external-fetch",
            "configs/entry-message.yml",
        ),
        (
            "queue-no-enqueue-in-transaction",
            "fixture/behavior",
            "configs/entry-message.yml",
        ),
    ] {
        let base = rules_dir.join(rule);
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "--jobs",
                "1",
                "check",
                "--format",
                "json",
                "--root",
            ])
            .arg(base.join(fixture))
            .arg("--config")
            .arg(base.join(config))
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|err| {
            panic!("{rule} {fixture}: {err}\nstdout: {stdout}\nstderr: {stderr}")
        });
        let rules = report["rules"].as_array().expect("rules array");
        assert!(
            !rules.is_empty(),
            "{rule} {fixture} produced no findings: {stdout}"
        );
        for item in rules
            .iter()
            .chain(report["advisories"].as_array().into_iter().flatten())
        {
            if item["rule"].as_str() != Some(rule) {
                continue;
            }
            let message = item["message"].as_str().expect("message string");
            let rest = message
                .strip_prefix("Release it first. ")
                .unwrap_or_else(|| panic!("{rule} {fixture}: bad prefix in {message:?}"));
            assert!(
                !rest.is_empty(),
                "{rule} {fixture}: missing rule text in {message:?}"
            );
        }
    }
}
