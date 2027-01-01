use super::{check, RULE_ID};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    DisableDirectivePolicy, NoMistakesConfig,
};
use std::path::Path;

#[test]
fn standalone_check_reports_deleted_allowlisted_file() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-max-lines-per-file/fixture/allow-audit"),
    );
    let config = NoMistakesConfig {
        report_unused_allow_entries: DisableDirectivePolicy::Report,
        rules: vec![RuleDef {
            rule: RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "srcMax: 3\nallow:\n  - AllowedOverLimit.swift\n  - DeletedLegacy.swift",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let findings = check(&root, &config).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("DeletedLegacy.swift"));
}
