use super::*;
use no_mistakes_postgres_sql::statement_facts::{PlanStatementKey, SqlPlanQuery};
use no_mistakes_postgres_sql::{SqlComplexQuery, SqlQueryComplexity};
use std::collections::BTreeSet;
use std::path::Path;

fn compile_options(opts: &Options) -> anyhow::Result<CompiledOptions> {
    compile_with_scope(opts, || Ok(())).map(|(_, policy)| policy)
}

fn evidence(yaml: &str) -> plan_evidence::Compiled {
    compile_options(&serde_yaml::from_str(yaml).unwrap())
        .unwrap()
        .plan_evidence
        .unwrap()
}

fn compile_err(yaml: &str) -> String {
    match compile_options(&serde_yaml::from_str(yaml).unwrap()) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected a configuration error"),
    }
}

fn query(id: Option<&str>, unproven: bool, kind: SqlQueryComplexity) -> SqlPlanQuery {
    SqlPlanQuery {
        query: SqlComplexQuery {
            line: 4,
            kinds: BTreeSet::from([kind]),
            plan_scenario: id.map(str::to_string),
        },
        column: 1,
        key: PlanStatementKey::scenario("SELECT DISTINCT id FROM items").unwrap(),
        marker_unproven: unproven,
    }
}

const MANIFEST: &str = r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: EXPLAIN_SCENARIO_IDS
"#;

#[test]
fn manifests_compile_without_a_plan_directory_and_enable_the_check() {
    let policy = compile_options(&serde_yaml::from_str(MANIFEST).unwrap()).unwrap();
    assert!(checks(&policy).iter().any(|check| check == "plan-evidence"));
    let evidence = policy.plan_evidence.unwrap();
    assert!(evidence.has_manifests());
    assert!(!evidence.has_scenarios());
    let (findings, directory) =
        plan_evidence::collect(Path::new("."), &[], &evidence, |_| false).unwrap();
    assert!(findings.is_empty());
    assert!(directory.is_none());
}

#[test]
fn manifests_without_executors_name_the_option() {
    let error = compile_err(
        r#"
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: EXPLAIN_SCENARIO_IDS
"#,
    );
    assert!(error.contains("scenarioManifests"), "{error}");
    assert!(error.contains("requires configured executors"), "{error}");
}

#[test]
fn omitted_directory_without_manifests_is_a_config_error() {
    let error = compile_err(
        r#"
bannedStatements: []
planEvidence:
  shapes: [distinct]
"#,
    );
    assert!(
        error.contains("directory is required unless scenarioManifests is set"),
        "{error}"
    );
}

#[test]
fn manifest_entries_reject_empty_absolute_and_duplicate_bindings() {
    for (yaml, needle) in [
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests: []
"#,
            "expected at least one manifest export",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: /tmp/ids.mts
      binding: IDS
"#,
            "repository-relative file",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: 1bad
"#,
            "invalid binding",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ./ids.mts
      binding: IDS
    - file: ids.mts
      binding: IDS
"#,
            "duplicate manifest export",
        ),
    ] {
        let error = compile_err(yaml);
        assert!(error.contains(needle), "{error}");
    }
}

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
    });
    file.complex_queries.push(SqlComplexQuery {
        line: 2,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: Some("missing".to_string()),
    });
    let mut opaque = file.clone();
    opaque.query_marker_tokens_unavailable = true;
    opaque.complex_queries = vec![SqlComplexQuery {
        line: 4,
        kinds: BTreeSet::from([SqlQueryComplexity::Distinct]),
        plan_scenario: None,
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

#[test]
fn embedded_scenarios_still_require_a_directory() {
    let error = compile_err(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: IDS
  embeddedScenarios:
    - id: jobs
      sql: SELECT DISTINCT id FROM items
"#,
    );
    assert!(
        error.contains("directory is required when embeddedScenarios is set"),
        "{error}"
    );
}

#[test]
fn manifest_findings_follow_membership_and_unproven_markers() {
    let evidence = evidence(MANIFEST);
    let allowed = BTreeSet::from(["example".to_string()]);
    assert!(evidence
        .manifest_finding(
            &allowed,
            "q.ts",
            &query(Some("example"), false, SqlQueryComplexity::Distinct)
        )
        .is_none());
    let unknown = evidence
        .manifest_finding(
            &allowed,
            "q.ts",
            &query(Some("other"), false, SqlQueryComplexity::Distinct),
        )
        .unwrap();
    assert!(unknown.message.contains("not exported"));
    assert_eq!(unknown.target.as_deref(), Some("plan-evidence"));
    let missing = evidence
        .manifest_finding(
            &allowed,
            "q.ts",
            &query(None, false, SqlQueryComplexity::Distinct),
        )
        .unwrap();
    assert!(missing.message.contains("/* plan-scenario:"));
    let unproven = evidence
        .manifest_finding(
            &allowed,
            "q.ts",
            &query(Some("example"), true, SqlQueryComplexity::Distinct),
        )
        .unwrap();
    assert!(unproven.message.contains("cannot be verified"));
    assert!(evidence
        .manifest_finding(
            &allowed,
            "q.ts",
            &query(None, false, SqlQueryComplexity::Lateral)
        )
        .is_none());
}

#[test]
fn unproven_markers_abstain_and_a_proven_violation_stays_definite() {
    use no_mistakes_postgres_engine::SqlVerdictStatus;
    let mut statement = no_mistakes_postgres_sql::SqlStatementFileFacts::default();
    statement
        .plan_queries
        .push(query(Some("example"), true, SqlQueryComplexity::Distinct));
    let abstained = super::verdicts::judge("plan-evidence", &statement, |_| {
        panic!("an unproven marker is not a definite violation")
    });
    assert_eq!(abstained.status, SqlVerdictStatus::Abstain);
    statement.plan_queries[0].marker_unproven = false;
    let violated = super::verdicts::judge("plan-evidence", &statement, |_| {
        Some(no_mistakes_rule_kernel::finding::RuleFinding {
            rule: RULE_ID.into(),
            file: "q.ts".into(),
            line: 1,
            message: "missing".into(),
            import: None,
            target: Some("plan-evidence".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
    });
    assert_eq!(violated.status, SqlVerdictStatus::Violation);
    assert!(violated.survives_unknown);
}
