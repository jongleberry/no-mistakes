use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-generated-column-predicates/fixture")
            .join(name),
    )
}

pub(super) fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

include!("tests/prepared_and_suppression.rs");

#[test]
fn native_temporary_tables_are_visible_only_during_their_own_session() {
    let root = fixture("review-followups");
    let files = vec![
        root.join("sql/temp-session.sql"),
        root.join("sql/other-session.sql"),
    ];
    let config = config_yaml("sqlInclude: ['sql/**/*.sql']\nfunctions: [lower]\n");
    let findings = check_with_files(&root, &config, &files).unwrap();
    let actual: Vec<_> = findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
    assert_eq!(
        actual,
        [
            ("sql/temp-session.sql", 2),
            ("sql/temp-session.sql", 3),
            ("sql/temp-session.sql", 6)
        ],
        "{findings:#?}"
    );
}

#[test]
fn temporary_relation_shadows_bare_permanent_columns_only_while_live() {
    let root = fixture("review-followups");
    let files = vec![root.join("sql/temp-shadow.sql")];
    let config = config_yaml("sqlInclude: ['sql/**/*.sql']\nfunctions: [lower]\n");
    let findings = check_with_files(&root, &config, &files).unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 7], "{findings:#?}");
}
