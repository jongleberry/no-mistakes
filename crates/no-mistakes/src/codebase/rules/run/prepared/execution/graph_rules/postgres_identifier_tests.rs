use super::*;
use crate::codebase::postgres::check_analysis::map::PostgresMapFacts;
use crate::codebase::postgres::prepared::{EmbeddedSqlParseFailure, PreparedPostgresFacts};
use crate::config::v2::schema::{RuleDef, RuleScope};
use std::collections::HashMap;
use std::sync::Arc;

fn sqlx_rule() -> RuleDef {
    RuleDef {
        rule: crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER.into(),
        scope: Some(RuleScope::Repository),
        include: vec!["src/**/*.rs".into()],
        options: serde_yaml::from_str(
            "importSpecifier: sqlx\nexecutorNames: [query]\ninclude: ['src/**/*.rs']",
        )
        .unwrap(),
        ..Default::default()
    }
}

fn failure(application: &Arc<RuleDef>, path: &std::path::Path) -> EmbeddedSqlParseFailure {
    EmbeddedSqlParseFailure {
        application: Arc::clone(application),
        path: path.to_path_buf(),
        message: "cannot parse string into token stream".into(),
    }
}

#[test]
fn sqlx_input_failures_are_recorded_before_the_identifier_rule_runs() {
    let root = Path::new("/repo");
    let rule = sqlx_rule();
    let application = Arc::new(rule.clone());
    let wrong_rule = Arc::new(RuleDef {
        rule: "postgres-no-mutable-sql-registry".into(),
        ..rule.clone()
    });
    let mut config = crate::config::v2::NoMistakesConfig::default();
    config.rules.push(rule);
    let prepared = PreparedPostgresFacts {
        embedded_parse_failures: vec![
            failure(&application, &root.join("src/broken.rs")),
            failure(&application, &root.join("src/broken.ts")),
            failure(&application, &root.join("tests/broken.rs")),
            failure(&wrong_rule, &root.join("src/other.rs")),
        ],
        ..Default::default()
    };
    let shared = crate::codebase::check_facts::CheckFactMap {
        postgres_payload: PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    let graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        root.to_path_buf(),
        HashMap::new(),
        HashMap::new(),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let output = collect_stage(
        crate::codebase::rules::GraphStage::All,
        GraphRuleRequest {
            root,
            config: &config,
            config_path: None,
            shared: &shared,
            prepared_graph: None,
            dependency_graph: Some(&graph),
            inferred_roots: None,
            sources: None,
            tsconfig_catalog: None,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
        },
        Some(&session),
    )
    .unwrap();
    assert!(output.findings.is_empty());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].consumer,
        crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER
    );
    assert_eq!(
        failures[0].file.as_deref(),
        Some(root.join("src/broken.rs").as_path())
    );
    assert_eq!(failures[0].message, "cannot parse string into token stream");
}
