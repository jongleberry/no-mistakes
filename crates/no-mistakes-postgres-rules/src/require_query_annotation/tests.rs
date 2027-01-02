use super::classify::prefix_status;
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    prefix: String,
    status: String,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-require-query-annotation/fixture/provenance-advice/prefix-proofs.json"
    )))
    .unwrap()
}

#[test]
fn saved_prefix_proofs_keep_incomplete_leaders_unproved() {
    for case in cases() {
        let expected = match case.status.as_str() {
            "violation" => SqlVerdictStatus::Violation,
            "proven-clear" => SqlVerdictStatus::ProvenClear,
            "abstain" => SqlVerdictStatus::Abstain,
            status => panic!("invalid saved status: {status}"),
        };
        assert_eq!(prefix_status(&case.prefix), expected, "{:?}", case.prefix);
    }
}

#[test]
fn prepared_prefixes_and_trusted_appends_preserve_evidence() {
    use no_mistakes_postgres_engine::{EmbeddedSqlKind, SqlEvidenceKind};
    for case in cases() {
        let call = EmbeddedSqlCall {
            kind: EmbeddedSqlKind::Dynamic,
            sql_text: Some(case.prefix.clone()),
            ..Default::default()
        };
        let prefix = Some(case.prefix);
        let result = evaluate(
            &call,
            |_| true,
            || false,
            || None,
            || (case.status != "abstain").then_some(&prefix),
        );
        assert_eq!(result.0, prefix_status(call.sql_text.as_deref().unwrap()));
        if result.0 == SqlVerdictStatus::Violation {
            assert_eq!(result.2, ["opaque-sql-tail"]);
        }
        if result.0 == SqlVerdictStatus::ProvenClear {
            let trusted = evaluate(&call, |_| true, || true, || None, || None);
            assert_eq!(trusted.1, Some(SqlEvidenceKind::VerifiedPrefix));
            assert_eq!(trusted.3, prefix);
        }
    }
    let composed = EmbeddedSqlCall {
        kind: EmbeddedSqlKind::Composed,
        ..Default::default()
    };
    let unresolved = evaluate(&composed, |_| true, || false, || Some(&None), || None);
    assert_eq!(unresolved.0, SqlVerdictStatus::Abstain);
}

#[test]
fn invalid_only_and_exhaustive_variants_have_distinct_verdicts() {
    use no_mistakes_postgres_engine::{EmbeddedSqlVariant, SqlEvidenceKind};
    let variants = cases()
        .into_iter()
        .filter(|case| case.status != "abstain")
        .map(|case| EmbeddedSqlVariant {
            sql_text: case.prefix,
            sql_source_offsets: Default::default(),
            invocations: Default::default(),
            line: 1,
            sql_source_positions: Vec::new(),
            recovered_placeholder_positions: Vec::new(),
            append_sites: Vec::new(),
            first_append_offset: None,
            lookup_disjoint: false,
            variants_truncated: false,
            poisoned_member: false,
            poisoned_member_position: None,
            closed_domain: true,
            type_annotation: false,
        })
        .collect();
    let call = EmbeddedSqlCall {
        variants,
        ..Default::default()
    };
    let invalid = evaluate(&call, |_| false, || false, || None, || None);
    assert_eq!(invalid.0, SqlVerdictStatus::Abstain);
    assert_eq!(invalid.2, ["invalid-composed-sql"]);
    let complete = evaluate(&call, |_| true, || false, || None, || None);
    assert_eq!(complete.0, SqlVerdictStatus::Violation);
    assert_eq!(complete.1, Some(SqlEvidenceKind::ExhaustiveUnion));
}
