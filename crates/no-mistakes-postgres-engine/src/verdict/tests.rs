use super::record::{record_sql_policy_verdicts, SqlPolicyVerdictContext};
use super::{
    combine_sql_verdicts, sql_evidence_for_call, EmbeddedSqlCall, EmbeddedSqlKind,
    EmbeddedSqlOptions, SqlBranchJudgment, SqlEvidenceKind, SqlObligationVerdict, SqlVerdictStatus,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    branches: Vec<String>,
    exhaustive: bool,
    positive_survives_unknown: bool,
    expected: String,
}

fn parse(value: &str) -> SqlVerdictStatus {
    match value {
        "violation" => SqlVerdictStatus::Violation,
        "proven-clear" => SqlVerdictStatus::ProvenClear,
        "abstain" => SqlVerdictStatus::Abstain,
        _ => panic!("invalid saved verdict case: {value}"),
    }
}

#[test]
fn saved_branch_proofs_preserve_implicit_unknown() {
    let cases: Vec<Case> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-verdicts/fixture/branch-proofs.json"
    )))
    .unwrap();
    for case in cases {
        let branches = case
            .branches
            .iter()
            .map(|value| parse(value))
            .collect::<Vec<_>>();
        assert_eq!(
            combine_sql_verdicts(&branches, case.exhaustive, case.positive_survives_unknown,),
            parse(&case.expected),
            "branches: {:?}, exhaustive: {}",
            case.branches,
            case.exhaustive
        );
    }
}

#[test]
fn patch_gap_dynamic_exact_call_is_a_verified_prefix() {
    let call = EmbeddedSqlCall {
        kind: EmbeddedSqlKind::Dynamic,
        ..Default::default()
    };
    assert_eq!(
        sql_evidence_for_call(&call, SqlVerdictStatus::ProvenClear),
        Some(SqlEvidenceKind::VerifiedPrefix)
    );
}

fn embedded(calls: Vec<EmbeddedSqlCall>) -> crate::EmbeddedSqlFileFacts {
    use crate::EmbeddedSqlFileFacts;
    let call_spans = vec![(1, 2); calls.len()];
    EmbeddedSqlFileFacts {
        sql_outputs: None,
        lock_helper_summaries: Default::default(),
        imported_lock_helpers: Default::default(),
        inventory_helpers: Default::default(),
        inventory_helper_invocations: Default::default(),
        inventory_helper_calls: Default::default(),
        transaction_callbacks: Default::default(),
        path: std::path::PathBuf::from("query.ts"),
        executor_bindings: Vec::new(),
        calls,
        call_spans,
        forwarded_sql_slots: Default::default(),
        exported_helpers: Default::default(),
        exported_constants: Default::default(),
        exported_const_records: Default::default(),
        imported_record_escapes: Vec::new(),
        static_fragments: Default::default(),
        exported_programs: Default::default(),
        silent_functions: Default::default(),
        function_return_fragments: Default::default(),
        pending_imported: Vec::new(),
        imported_call_lines: Default::default(),
        source_comment_spans: Vec::new(),
        rust: None,
        rust_sql_executions: Vec::new(),
        fragments: Vec::new(),
        fragment_variants: Vec::new(),
        fragment_sites: Vec::new(),
        call_fragments: Default::default(),
        runtime_loop_appends: Vec::new(),
        param_append_fragments: Vec::new(),
        matched_factory_names: Vec::new(),
        matched_type_names: Vec::new(),
        pending_relative: Default::default(),
        undeclared_executor_types: Vec::new(),
        unproven_member_queries: Vec::new(),
        postgres_rule_ids: Vec::new(),
        record_unproven_spans: true,
        object_queries: Default::default(),
        query_starts: Default::default(),
        ratchet_unproven: None,
        explain_write_rollback: Vec::new(),
        composed_builders: Vec::new(),
        unread_executor_lines: Vec::new(),
    }
}

fn record(
    verdicts: &mut Vec<SqlObligationVerdict>,
    calls: Vec<EmbeddedSqlCall>,
    statements: &[crate::SqlStatementFileFacts],
    checks: &[String],
    judge: impl Fn(&str, &EmbeddedSqlCall, &crate::SqlStatementFileFacts) -> SqlBranchJudgment,
) {
    let embedded = embedded(calls);
    record_sql_policy_verdicts(
        SqlPolicyVerdictContext {
            record: |v| verdicts.push(v),
            embedded: &embedded,
            statements,
        },
        "postgres-rule",
        "query.ts",
        &EmbeddedSqlOptions::default(),
        checks,
        false,
        judge,
    );
}

#[test]
fn text_without_prepared_statement_facts_abstains() {
    let mut verdicts = Vec::new();
    let call = EmbeddedSqlCall {
        sql_text: Some("SELECT 1".to_string()),
        kind: EmbeddedSqlKind::Inline,
        ..Default::default()
    };
    record(
        &mut verdicts,
        vec![call],
        &[],
        &["bound".to_string()],
        |_, _, _| panic!("missing facts are not judged"),
    );

    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0].status, SqlVerdictStatus::Abstain);
    assert_eq!(
        verdicts[0].residual_reasons,
        vec!["missing-prepared-sql-facts".to_string()]
    );
}

#[test]
fn unanalyzable_parse_failure_keeps_a_violation_that_survives_unknown() {
    let mut verdicts = Vec::new();
    let call = EmbeddedSqlCall {
        kind: EmbeddedSqlKind::Dynamic,
        sql_text: Some("INSERT INTO items (id) VALUES (1)".to_string()),
        ..Default::default()
    };
    let statement = crate::SqlStatementFileFacts {
        parse_failed: true,
        ..Default::default()
    };
    record(
        &mut verdicts,
        vec![call],
        std::slice::from_ref(&statement),
        &["replay".to_string()],
        |_, _, _| SqlBranchJudgment::violation(true),
    );

    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0].status, SqlVerdictStatus::Violation);
    assert!(verdicts[0]
        .residual_reasons
        .iter()
        .any(|reason| reason == "invalid-sql"));
}
