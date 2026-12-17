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
    }
    // postgres-relational-storage reported stale allowances as failing rule
    // findings before the shared audit, so its unused entries stay in `rules`.
    let complete_rules = reports["complete"]["report"]["rules"].as_array().unwrap();
    let complete_stale: Vec<_> = complete_rules
        .iter()
        .filter(|finding| finding["rule"] == "unused-allow-entry")
        .collect();
    assert_eq!(complete_stale.len(), 2, "{complete_rules:#?}");
    assert!(complete_stale.iter().all(|finding| {
        matches!(
            finding["target"].as_str(),
            Some("column:dependent.aliased_id" | "column:orders.owner_id")
        )
    }));
    assert!(reports["complete"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(reports["partial"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!reports["partial"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["rule"] == "unused-allow-entry"));
    let index_report = &reports["unknown_index"]["report"];
    assert!(index_report["rules"].as_array().unwrap().is_empty());
    assert!(index_report["advisories"].as_array().unwrap().is_empty());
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
