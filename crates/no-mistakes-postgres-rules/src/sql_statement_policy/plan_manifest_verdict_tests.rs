use super::plan_manifest_tests::{evidence, query};
use super::*;
use no_mistakes_postgres_sql::SqlQueryComplexity;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn unproven_markers_abstain_and_a_proven_violation_stays_definite() {
    use no_mistakes_postgres_engine::SqlVerdictStatus;
    let mut statement = no_mistakes_postgres_sql::SqlStatementFileFacts::default();
    statement
        .plan_queries
        .push(query(Some("example"), true, SqlQueryComplexity::Distinct));
    let abstained =
        super::verdicts::judge("plan-evidence", &statement, |_| PlanEvidenceCheck::Unproven);
    assert_eq!(abstained.status, SqlVerdictStatus::Abstain);
    statement.plan_queries[0].marker_unproven = false;
    let violated = super::verdicts::judge("plan-evidence", &statement, |_| {
        PlanEvidenceCheck::Violation
    });
    assert_eq!(violated.status, SqlVerdictStatus::Violation);
    assert!(violated.survives_unknown);
}

#[test]
fn saved_plan_miss_stays_a_violation_when_the_marker_is_unproven() {
    use no_mistakes_postgres_engine::SqlVerdictStatus;
    let evidence = evidence(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  directory: plans
  shapes: [distinct]
  embeddedScenarios:
    - id: jobs
      sql: SELECT DISTINCT owner FROM jobs
"#,
    );
    let plan = query(Some("example"), true, SqlQueryComplexity::Distinct);
    let saved = evidence.finding(
        Some(Path::new("plans")),
        |_, _| None,
        "q.ts",
        &plan.query,
        &plan.key,
    );
    assert!(saved.is_some());
    let mut statement = no_mistakes_postgres_sql::SqlStatementFileFacts::default();
    statement.plan_queries.push(plan);
    let judged = super::verdicts::judge("plan-evidence", &statement, |_| {
        classify_plan_evidence(true, false, true)
    });
    assert_eq!(judged.status, SqlVerdictStatus::Violation);
    assert!(judged.survives_unknown);
}

#[test]
fn unproven_marker_outside_manifest_shapes_is_proven_clear() {
    use no_mistakes_postgres_engine::SqlVerdictStatus;
    let evidence = evidence(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [union]
  scenarioManifests:
    - file: ids.mts
      binding: EXPLAIN_SCENARIO_IDS
"#,
    );
    let allowed = BTreeSet::from(["example".to_string()]);
    let plan = query(Some("example"), true, SqlQueryComplexity::Distinct);
    assert!(evidence.manifest_finding(&allowed, "q.ts", &plan).is_none());
    let mut statement = no_mistakes_postgres_sql::SqlStatementFileFacts::default();
    statement.plan_queries.push(plan);
    let judged = super::verdicts::judge("plan-evidence", &statement, |_| {
        classify_plan_evidence(false, false, true)
    });
    assert_eq!(judged.status, SqlVerdictStatus::ProvenClear);
}
