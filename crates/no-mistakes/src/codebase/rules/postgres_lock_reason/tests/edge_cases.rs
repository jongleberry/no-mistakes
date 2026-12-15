use super::super::RULE_ID;
use crate::config::v2::schema::{RuleDef, RuleSeverity};

#[test]
fn rule_def_round_trip_preserves_explicit_error_severity_for_lock_reason() {
    let rule: RuleDef = serde_yaml::from_str(&format!(
        "rule: {RULE_ID}\nscope: repository\nseverity: error\n"
    ))
    .unwrap();
    assert_eq!(rule.severity, RuleSeverity::Error);
    let serialized = serde_yaml::to_string(&rule).unwrap();
    let round_tripped: RuleDef = serde_yaml::from_str(&serialized).unwrap();
    assert_eq!(round_tripped.severity, RuleSeverity::Error);
}

#[test]
fn unmatched_advisory_in_do_reports_unanalyzable_for_native_and_embedded() {
    let root = super::fixture("unmatched-advisory");
    let config = super::rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "sqlInclude": ["sql/**/*.sql"],
        "unanalyzable": "report",
    }));
    let files = vec![root.join("sql/advisory.sql"), root.join("src/app.ts")];
    let findings = super::check_with_files(&root, &config, &files).unwrap();
    assert!(
        findings.iter().any(|f| {
            f.file == "sql/advisory.sql"
                && f.message
                    .contains("advisory lock call could not be matched to its SQL source")
        }),
        "{findings:#?}"
    );
    assert!(
        findings.iter().any(|f| {
            f.file == "src/app.ts"
                && f.message
                    .contains("advisory lock call could not be matched to its SQL source")
        }),
        "{findings:#?}"
    );
    let with_helper = super::rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "helpers": ["pg_catalog.pg_advisory_xact_lock"],
        "sqlInclude": ["sql/**/*.sql"],
        "unanalyzable": "report",
    }));
    let helper_findings = super::check_with_files(&root, &with_helper, &files).unwrap();
    assert!(
        helper_findings.iter().all(|f| !f
            .message
            .contains("advisory lock call could not be matched to its SQL source")),
        "{helper_findings:#?}"
    );
    assert!(
        helper_findings
            .iter()
            .any(|f| f.file == "sql/advisory.sql" && f.target.as_deref() == Some("helper")),
        "{helper_findings:#?}"
    );
    assert!(
        helper_findings
            .iter()
            .any(|f| f.file == "src/app.ts" && f.target.as_deref() == Some("helper")),
        "{helper_findings:#?}"
    );
}
