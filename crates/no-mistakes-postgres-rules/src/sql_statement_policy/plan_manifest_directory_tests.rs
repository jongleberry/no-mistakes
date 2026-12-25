use super::plan_manifest_tests::{compile_err, evidence};
use super::*;
use no_mistakes_postgres_sql::{SqlComplexQuery, SqlQueryComplexity};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn directory_edges_and_saved_plan_files_are_checked() {
    let dot = evidence(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  directory: .
  shapes: [distinct]
"#,
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut file = no_mistakes_postgres_sql::SqlSchemaFileFacts {
        path: root.join("src/lib.rs"),
        ..Default::default()
    };
    file.complex_queries.push(SqlComplexQuery {
        line: 1,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: None,
        statement_hash: String::new(),
    });
    file.complex_queries.push(SqlComplexQuery {
        line: 2,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: Some("missing".to_string()),
        statement_hash: String::new(),
    });
    let mut opaque = file.clone();
    opaque.query_marker_tokens_unavailable = true;
    opaque.complex_queries = vec![SqlComplexQuery {
        line: 4,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: None,
        statement_hash: String::new(),
    }];
    let (findings, directory) =
        plan_evidence::collect(root, &[&file, &opaque], &dot, |_| false).unwrap();
    assert!(directory.is_some());
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("`-- plan-scenario:")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("no JSON artifact")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("tokenization failed")));
    let saved = evidence(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  directory: fixtures/sql_cross_file
  shapes: [distinct]
"#,
    );
    let mut present = no_mistakes_postgres_sql::SqlSchemaFileFacts {
        path: root.join("src/lib.rs"),
        ..Default::default()
    };
    present.complex_queries.push(SqlComplexQuery {
        line: 5,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: Some("edges".to_string()),
        statement_hash: String::new(),
    });
    let (saved_findings, _) = plan_evidence::collect(root, &[&present], &saved, |_| true).unwrap();
    assert!(saved_findings.is_empty());
    for (yaml, needle) in [
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  directory: /tmp/plans
  shapes: [distinct]
"#,
            "repository-relative directory",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  directory: ../plans
  shapes: [distinct]
"#,
            "repository-relative directory",
        ),
        (
            r#"
bannedStatements: []
planEvidence:
  directory: plans
  shapes: [distinct]
  embeddedScenarios:
    - id: jobs
      sql: SELECT DISTINCT id FROM items
"#,
            "embeddedScenarios requires configured executors",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ../ids.mts
      binding: IDS
"#,
            "repository-relative file",
        ),
    ] {
        let error = compile_err(yaml);
        assert!(error.contains(needle), "{error}");
    }
}
