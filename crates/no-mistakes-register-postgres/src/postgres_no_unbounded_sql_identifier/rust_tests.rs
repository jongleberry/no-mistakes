use super::{application, rust, RULE_ID};
use crate::postgres_sql_cross_file::{compile, Options};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::postgres::check_analysis::map::PostgresMapFacts;
use no_mistakes_core::codebase::postgres::prepared::PreparedPostgresFacts;
use no_mistakes_core::codebase::postgres::EmbeddedSqlFileFacts;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_postgres_engine::{EmbeddedSqlIdentifierOrigin, EmbeddedSqlIdentifierOriginKind};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn origin(placeholder: u32, target: &str) -> EmbeddedSqlIdentifierOrigin {
    EmbeddedSqlIdentifierOrigin {
        placeholder,
        target: target.into(),
        kind: EmbeddedSqlIdentifierOriginKind::Parameter,
    }
}

fn execution_with_origin(
    sql: &str,
    placeholder: u32,
    target: &str,
) -> no_mistakes_postgres_engine::RustSqlExecution {
    no_mistakes_postgres_engine::RustSqlExecution {
        line: 7,
        sql_text: sql.into(),
        identifier_origins: vec![origin(placeholder, target)],
        ..Default::default()
    }
}

#[test]
fn rust_identifier_origin_findings_are_aligned_to_sql_identifier_positions() {
    let file = PathBuf::from("/repo/src/queries.rs");
    for (placeholder, expected) in [(1, 1), (2, 0)] {
        let execution =
            execution_with_origin("SELECT id FROM sql_placeholder_1", placeholder, "table");
        let findings = rust::findings(Path::new("/repo"), &file, &[execution]);
        assert_eq!(findings.len(), expected);
        if expected == 1 {
            assert_eq!(findings[0].file, "src/queries.rs");
            assert_eq!(findings[0].line, 7);
            assert_eq!(findings[0].target.as_deref(), Some("table"));
            assert!(findings[0].message.contains("Bound `.bind`"));
        }
    }
    let execution = execution_with_origin("SELECT * FROM sql_placeholder_1 JOIN", 1, "table");
    assert!(rust::findings(Path::new("/repo"), &file, &[execution]).is_empty());
    assert!(rust::findings(Path::new("/repo"), &file, &[]).is_empty());
}

#[test]
fn repeated_identical_executions_report_one_finding() {
    let file = PathBuf::from("/repo/src/queries.rs");
    let executions = vec![
        execution_with_origin("SELECT id FROM sql_placeholder_1", 1, "table"),
        execution_with_origin("SELECT id FROM sql_placeholder_1", 1, "table"),
    ];
    assert_eq!(
        rust::findings(Path::new("/repo"), &file, &executions).len(),
        1
    );
}

#[test]
fn application_scan_reports_rust_identifier_origins() {
    let root = PathBuf::from("/repo");
    let file = root.join("src/queries.rs");
    let options = Options {
        include: vec!["src/**/*.rs".into()],
        import_specifier: "sqlx".into(),
        executor_names: vec!["query".into()],
        ..Default::default()
    };
    let compiled = compile(RULE_ID, &options).unwrap();
    let embedded = EmbeddedSqlFileFacts {
        path: file.clone(),
        rust_sql_executions: vec![execution_with_origin(
            "SELECT id FROM sql_placeholder_1",
            1,
            "table",
        )],
        ..Default::default()
    };
    let prepared = {
        let mut __init = PreparedPostgresFacts::default();
        __init.non_ts_embedded = BTreeMap::from([(
            (file.clone(), compiled.embedded.clone()),
            Arc::new(embedded),
        )]);
        __init
    };
    let facts = {
        let mut __init = CheckFactMap::default();
        __init.files = vec![file.clone()];
        __init.postgres_payload = {
            let mut __init = PostgresMapFacts::default();
            __init.prepared = prepared;
            __init
        }
        .into_payload();
        __init
    };
    let mut config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(
            "importSpecifier: sqlx\nexecutorNames: [query]\ninclude: ['src/**/*.rs']",
        )
        .unwrap(),
        ..Default::default()
    });
    let graph = from_raw_maps(root.clone(), HashMap::new(), HashMap::new());
    let findings =
        application::check(&root, &config, &config.rules[0], 0, &graph, &facts, None).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "src/queries.rs");
    assert_eq!(findings[0].target.as_deref(), Some("table"));
}
