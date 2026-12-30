use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_sql_shape_policy.

pub(super) fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-shape-policy/fixture")
            .join(name),
    )
}

pub(super) fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

pub(super) const BANNED: &str = r#"
sqlInclude: ["sql/**/*.sql"]
bannedShapes:
  - correlated-exists-set-operation
  - not-in-subquery
  - count-for-existence
"#;

#[test]
fn suppression_directives_hide_the_new_shapes() {
    let root = fixture("suppress-shapes");
    let config = config_yaml(BANNED);
    for name in ["sql/next-line.sql", "sql/line.sql", "sql/file.sql"] {
        let file = root.join(name);
        let mut findings = check_with_files(&root, &config, std::slice::from_ref(&file)).unwrap();
        assert!(!findings.is_empty(), "{name} {findings:?}");
        let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
        no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        assert!(findings.is_empty(), "{name} {findings:?}");
    }
}

#[test]
fn repeated_shape_scans_match() {
    let root = fixture("fail-shapes");
    let sql = root.join("sql/not-in.sql");
    let config = config_yaml(BANNED);
    let first = check_with_files(&root, &config, std::slice::from_ref(&sql)).unwrap();
    let second = check_with_files(&root, &config, std::slice::from_ref(&sql)).unwrap();
    assert_eq!(first, second);
}
