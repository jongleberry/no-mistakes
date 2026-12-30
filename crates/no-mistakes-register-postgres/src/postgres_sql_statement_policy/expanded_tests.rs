use super::{tests::fixture, *};
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};

// Output cases moved to cli_postgres_snapshot_sql_statement_policy.

fn config(settings: bool) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef { rule: RULE_ID.into(), scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(if settings {
                "bannedStatements: [ddl]\nbannedSettings: [session_replication_role, app.guard]\nimportSpecifier: '@example/db'\nunanalyzableSql: ignore"
            } else { "bannedStatements: [ddl]\nsqlInclude: ['**/*.sql']" }).unwrap(), ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn new_findings_honor_existing_sql_suppression() {
    let root = fixture("expanded");
    let files = [root.join("disabled.sql")];
    let mut findings = check_with_files(&root, &config(true), &files).unwrap();
    assert_eq!(findings.len(), 2);
    let sources = super::super::source_store_for_files(&files);
    super::super::suppress_rule_findings_with_sources(&root, &mut findings, &sources);
    assert!(findings.is_empty());
}
