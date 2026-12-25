use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::process::Command;

const RULE: &str = "postgres-relational-storage";

#[test]
fn postgres_relational_storage_check_json_snapshot() {
    let cases = [
        ("fail", "fail", "catalog-migrations.yml"),
        ("pass", "pass", "pass-migrations.yml"),
        ("encoded", "fail", "encoded.yml"),
        ("stale", "stale", "stale.yml"),
        ("mismatch", "mismatch", "mismatch.yml"),
        ("opaque_alias", "opaque-alias", "opaque-alias.yml"),
        ("enums", "enums", "catalog.yml"),
        ("custom_message", "fail", "custom-message.yml"),
        ("severity_advisory", "fail", "severity-advisory.yml"),
        ("project", "fail", "project.yml"),
        ("excluded", "fail", "excluded.yml"),
        ("off", "fail", "off.yml"),
        ("missing_catalog", "missing-catalog", "catalog.yml"),
        ("file_disable", "file-disable", "catalog.yml"),
        ("line_disable", "line-disable", "catalog.yml"),
        ("next_line_disable", "next-line-disable", "catalog.yml"),
        ("missing_path", "fail", "missing-path.yml"),
        ("bad_reason", "fail", "bad-reason.yml"),
        ("invalid_object", "fail", "invalid-object.yml"),
        ("duplicate", "fail", "duplicate.yml"),
        ("unknown_option", "fail", "unknown-option.yml"),
        ("empty_type", "fail", "empty-type.yml"),
        ("ordering", "ordering", "catalog.yml"),
        (
            "coalesce_aliases",
            "coalesce-aliases",
            "coalesce-aliases.yml",
        ),
        ("case_aliases", "case-aliases", "case-aliases.yml"),
        (
            "shared_primary_keys",
            "shared-primary-keys",
            "shared-primary-keys.yml",
        ),
        (
            "shared_primary_keys_default_off",
            "shared-primary-keys",
            "catalog-migrations.yml",
        ),
        (
            "encoded_name_patterns",
            "encoded-name-patterns",
            "encoded-name-patterns.yml",
        ),
        (
            "pattern_exceptions",
            "pattern-exceptions",
            "pattern-exceptions.yml",
        ),
        (
            "composite_primary_keys",
            "composite-primary-keys",
            "composite-primary-keys.yml",
        ),
        (
            "composite_primary_keys_default_off",
            "composite-primary-keys",
            "composite-primary-keys-default-off.yml",
        ),
        (
            "composite_primary_keys_excluded",
            "composite-primary-keys",
            "composite-primary-keys-excluded.yml",
        ),
        (
            "composite_primary_keys_unknown",
            "composite-primary-keys-unknown",
            "composite-primary-keys-unknown.yml",
        ),
        (
            "composite_primary_keys_catalog",
            "composite-primary-keys-catalog",
            "composite-primary-keys-catalog.yml",
        ),
        (
            "conflict_composite_pk",
            "composite-primary-keys",
            "conflict-composite-pk.yml",
        ),
        (
            "generated_composite_keys_off",
            "generated-composite-keys",
            "generated-composite-keys-off.yml",
        ),
        (
            "generated_composite_keys",
            "generated-composite-keys",
            "generated-composite-keys.yml",
        ),
        (
            "generated_composite_keys_reviewed",
            "generated-composite-keys",
            "generated-composite-keys-reviewed.yml",
        ),
        (
            "generated_composite_keys_catalog",
            "composite-primary-keys-catalog",
            "generated-composite-keys-catalog.yml",
        ),
        (
            "conflict_generated_composite_keys",
            "generated-composite-keys",
            "conflict-generated-composite-keys.yml",
        ),
        ("check_json_off", "fail", "check-json-off.yml"),
        ("conflict_json_off", "fail", "conflict-json-off.yml"),
        (
            "conflict_shared_pk",
            "shared-primary-keys",
            "conflict-shared-pk.yml",
        ),
        (
            "conflict_both_object_pattern",
            "fail",
            "conflict-both-object-pattern.yml",
        ),
        ("invalid_pattern_regex", "fail", "invalid-pattern-regex.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(RULE, "fixture", fixture),
            if fixture.ends_with("-disable") {
                rules_path(RULE, "fixture", fixture).join(".no-mistakes.yml")
            } else {
                rules_path(RULE, "configs", config)
            },
        )
    });
    assert_saved_fixture("postgres_relational_storage", &cases);
}

#[test]
fn postgres_relational_storage_reports_policy_columns_and_honors_line_suppression() {
    let fail = check_json("fail", "catalog.yml");
    assert_eq!(fail["rules"].as_array().unwrap().len(), 7);
    let line = check_json("line-disable", "catalog.yml");
    let messages: Vec<_> = line["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["message"].as_str().unwrap())
        .collect();
    assert!(
        messages.iter().all(|message| !message.contains("owner_id")),
        "{messages:#?}"
    );
    assert!(messages
        .iter()
        .any(|message| message.contains("column:orders.note")));
    let file = check_json("file-disable", "catalog.yml");
    assert!(file["rules"].as_array().unwrap().is_empty(), "{file:#?}");
}

#[test]
fn postgres_relational_storage_defers_stale_aliases_on_partial_replay() {
    let root = rules_path(RULE, "fixture", "migration-alias-audit");
    let cases = [
        ("complete", root.clone(), root.join("complete.yml")),
        ("partial", root.clone(), root.join("partial.yml")),
        ("unknown_index", root.clone(), root.join("index.yml")),
    ];
    let reports =
        assert_saved_fixture_report("postgres_relational_storage_alias_audit", &cases, &[], &[]);
    for mode in ["complete", "partial"] {
        let rules = reports[mode]["report"]["rules"].as_array().unwrap();
        assert!(rules
            .iter()
            .any(|finding| finding["target"] == "column:orders.owner_id"
                && finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("is not a generated")));
        assert_eq!(
            rules
                .iter()
                .any(|finding| finding["target"] == "column:dependent.aliased_id"
                    && finding["message"]
                        .as_str()
                        .unwrap()
                        .contains("stale postgres-relational-storage aliases entry")),
            mode == "complete",
        );
    }
    let index_report = &reports["unknown_index"]["report"];
    let index_findings = index_report["rules"].as_array().unwrap();
    assert_eq!(index_findings.len(), 1);
    assert_eq!(index_findings[0]["target"], "column:orders.owner_id");
    assert!(index_findings[0]["message"]
        .as_str()
        .unwrap()
        .contains("stale postgres-relational-storage aliases entry"));
    let warnings = index_report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .starts_with("postgres-object-naming skipped checks"));
}

fn check_json(fixture: &str, config: &str) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(rules_path(RULE, "fixture", fixture))
        .arg("--config")
        .arg(if fixture.ends_with("-disable") {
            rules_path(RULE, "fixture", fixture).join(".no-mistakes.yml")
        } else {
            rules_path(RULE, "configs", config)
        })
        .args(["--format", "json", "--jobs", "1"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "status {:?}\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}
