use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

mod followups;

fn unit(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/identifier-length")
            .join(name),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(yaml).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn invalid_sql_include_is_a_config_error() {
    let path = unit("max-bytes.sql");
    let Err(error) = check_with_files(
        path.parent().unwrap(),
        &config("sqlInclude: [\"[\"]\nmaxBytes: 63\n"),
        std::slice::from_ref(&path),
    ) else {
        panic!("invalid sqlInclude should be rejected");
    };
    let error = error.to_string();
    assert!(
        error.contains("postgres-identifier-length option sqlInclude:"),
        "{error}"
    );
}
