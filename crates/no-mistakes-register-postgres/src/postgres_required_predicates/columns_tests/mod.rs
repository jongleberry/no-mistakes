// Output cases moved to cli_postgres_snapshot_required_predicates.
use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

mod catalog;
mod options;

pub(super) fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            &no_mistakes_core::test_support::rule_fixture_root("postgres-required-predicates"),
            name,
        ),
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

pub(super) const COLUMNS: &str = r#"
sqlInclude: ["sql/**/*.sql"]
schemaCatalogPath: schema.json
partitionKeys: require
partitionKeyExemptions: [{table: bare, reason: legacy incomplete snapshot fixture}]
relations:
  - table: orders
    requireColumns: [account_id]
"#;

pub(super) fn messages(findings: &[RuleFinding]) -> String {
    findings
        .iter()
        .map(|finding| finding.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}
