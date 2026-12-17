use super::plan_manifest_tests::{evidence, query, MANIFEST};
use super::*;
use no_mistakes_postgres_sql::SqlQueryComplexity;
use std::collections::BTreeSet;

#[test]
fn manifest_findings_follow_membership_and_unproven_markers() {
    assert_eq!(RULE_ID, "postgres-sql-statement-policy");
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
