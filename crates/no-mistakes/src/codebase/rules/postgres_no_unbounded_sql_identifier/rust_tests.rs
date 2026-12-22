use super::{application, rust, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::codebase::postgres::check_analysis::map::PostgresMapFacts;
use crate::codebase::postgres::prepared::PreparedPostgresFacts;
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlFileFacts};
use crate::codebase::rules::postgres_sql_cross_file::{compile, Options, SqlCall};
use crate::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_postgres_engine::{
    EmbeddedSqlIdentifierOrigin, EmbeddedSqlIdentifierOriginKind,
};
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

fn call_with_origin(sql: &str, placeholder: u32, target: &str) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line: 7,
        sql_text: Some(sql.into()),
        identifier_origins: vec![origin(placeholder, target)],
        ..Default::default()
    }
}

#[test]
fn rust_identifier_origin_findings_are_aligned_to_sql_identifier_positions() {
    let file = PathBuf::from("/repo/src/queries.rs");
    for (placeholder, expected) in [(1, 1), (2, 0)] {
        let owned = call_with_origin("SELECT id FROM sql_placeholder_1", placeholder, "table");
        let call = SqlCall {
            file: file.clone(),
            span: (10, 20),
            call: &owned,
        };
        let findings = rust::findings(Path::new("/repo"), &call);
        assert_eq!(findings.len(), expected);
        if expected == 1 {
            assert_eq!(findings[0].file, "src/queries.rs");
            assert_eq!(findings[0].line, 7);
            assert_eq!(findings[0].target.as_deref(), Some("table"));
            assert!(findings[0].message.contains("Bound `.bind`"));
        }
    }
    let owned = call_with_origin("SELECT * FROM sql_placeholder_1 JOIN", 1, "table");
    let call = SqlCall {
        file,
        span: (10, 20),
        call: &owned,
    };
    assert!(rust::findings(Path::new("/repo"), &call).is_empty());
    let empty = EmbeddedSqlCall::default();
    let call = SqlCall {
        file: PathBuf::from("/repo/src/queries.rs"),
        span: (10, 20),
        call: &empty,
    };
    assert!(rust::findings(Path::new("/repo"), &call).is_empty());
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
    let call = call_with_origin("SELECT id FROM sql_placeholder_1", 1, "table");
    let embedded = EmbeddedSqlFileFacts {
        path: file.clone(),
        calls: vec![call],
        call_spans: vec![(10, 20)],
        ..Default::default()
    };
    let prepared = PreparedPostgresFacts {
        non_ts_embedded: BTreeMap::from([(
            (file.clone(), compiled.embedded.clone()),
            Arc::new(embedded),
        )]),
        ..Default::default()
    };
    let facts = CheckFactMap {
        files: vec![file.clone()],
        postgres_payload: PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    let mut config = crate::config::v2::NoMistakesConfig::default();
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
    let findings = application::check(
        &root,
        &config,
        &config.rules[0],
        &graph,
        &facts,
        None,
    )
    .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "src/queries.rs");
    assert_eq!(findings[0].target.as_deref(), Some("table"));
}
