use super::{
    extract_embedded_sql_from_source, EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions,
    EmbeddedSqlVariant, MAX_EMBEDDED_SQL_VARIANTS,
};
use crate::{extract_sql_statement_facts_for_embedded_call, SqlCursorBound};
use std::path::PathBuf;

mod placeholder_provenance;

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

#[test]
fn public_call_versions_are_readable_and_legacy_construction_is_explicit() {
    let path = fixture("variants-conditional.ts");
    let source = std::fs::read_to_string(&path).expect("embedded SQL fixture");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let embedded = extract_embedded_sql_from_source(&path, &source, &options);
    let call = &embedded.calls[0];
    let versions: &[EmbeddedSqlVariant] = &call.variants;
    assert_eq!(MAX_EMBEDDED_SQL_VARIANTS, 16);
    assert_eq!(call.kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(
        versions
            .iter()
            .map(|version| version.sql_text.as_str())
            .collect::<Vec<_>>(),
        ["SELECT 1", "SELECT 2"]
    );
    assert!(versions
        .iter()
        .all(|version| version.sql_source_offsets.len() == version.sql_text.len()));

    // The version field is an intentional Rust contract addition; callers can
    // construct legacy calls with an empty list or a default struct update.
    let explicit = EmbeddedSqlCall {
        identifier_members: Vec::new(),
        poisoned_member: false,
        poisoned_member_position: None,
        deferred_template: None,
        identifier_failure: None,
        unresolved_input: None,
        unproven_receiver_evidence: None,
        lock_scope_analysis: false,
        track_share_lock_writes: false,
        track_redundant_prelocks: false,
        next_discarded_query: None,
        stable_prelock_parameters: Vec::new(),
        helper_definition: false,
        lock_helper: None,
        local_lock_helper_offset: None,
        candidate_transactions: Vec::new(),
        transaction_id: None,
        caller_transaction_id: None,
        transaction_line: None,
        transaction_isolation: Default::default(),
        executor_transaction_known: false,
        execution_unconditional: false,
        execution_awaited: false,
        execution_loop: None,
        execution_scope: 0,
        origin_range: (0, 0),
        execution_range: (0, 0),
        await_ranges: Vec::new(),
        execution_escaped: false,
        result_type_range: None,
        callback_transport: false,
        lock_helper_origin: false,
        execution_try: None,
        bound_value_origins: Vec::new(),
        bound_value_sql: None,
        bound_parameters: Vec::new(),
        variants: Vec::new(),
        line: call.line,
        callee: call.callee.clone(),
        sql_text: call.sql_text.clone(),
        kind: call.kind,
        declaration_line: call.declaration_line,
        sql_source_positions: call.sql_source_positions.clone(),
        sql_source_offsets: Default::default(),
        recovered_placeholder_positions: call.recovered_placeholder_positions.clone(),
        forms_limit_exceeded: false,
    };
    let defaulted = EmbeddedSqlCall {
        line: explicit.line,
        callee: explicit.callee.clone(),
        sql_text: explicit.sql_text.clone(),
        kind: explicit.kind,
        declaration_line: explicit.declaration_line,
        sql_source_positions: explicit.sql_source_positions.clone(),
        recovered_placeholder_positions: explicit.recovered_placeholder_positions.clone(),
        ..EmbeddedSqlCall::default()
    };
    assert_eq!(explicit, defaulted);
    assert_ne!(explicit, *call);
    assert!(format!("{call:?}").contains("EmbeddedSqlVariant"));
}

#[test]
fn public_embedded_call_composition_preserves_placeholder_provenance() {
    let path = fixture("public-statement-facts.ts");
    let source = std::fs::read_to_string(&path).expect("embedded SQL fixture");
    // Executor discovery is explicit, including through this public library helper.
    assert!(
        extract_embedded_sql_from_source(&path, &source, &EmbeddedSqlOptions::default())
            .calls
            .is_empty()
    );
    let options = EmbeddedSqlOptions::configured("@data-stores/psql", &[]);
    let embedded = extract_embedded_sql_from_source(&path, &source, &options);

    let recovered = &embedded.calls[0];
    assert_eq!(recovered.recovered_placeholder_positions.len(), 2);
    let facts = extract_sql_statement_facts_for_embedded_call(recovered)
        .expect("the call has recovered SQL");

    let sweep = &facts.sweeps[0];
    assert_eq!(sweep.table, "orders");
    assert_eq!(sweep.order_columns, ["id"]);
    let fake_marker_column = sweep
        .conjuncts
        .iter()
        .find(|conjunct| conjunct.text.contains("fake_id"))
        .expect("the user-authored marker-shaped identifier remains a predicate");
    assert!(fake_marker_column.cursor_columns.is_empty());

    let cursor = sweep
        .conjuncts
        .iter()
        .find(|conjunct| !conjunct.cursor_columns.is_empty())
        .expect("the interpolated cursor bind is recognized");
    assert_eq!(cursor.cursor_columns, ["id"]);
    assert_eq!(cursor.cursor_bound, Some(SqlCursorBound::Lower));

    assert!(extract_sql_statement_facts_for_embedded_call(&embedded.calls[1]).is_none());
}

#[test]
fn receiver_evidence_merge_and_match_semantics() {
    use crate::EmbeddedSqlReceiverEvidence;

    let mut evidence = EmbeddedSqlReceiverEvidence::factory("makeConnection");
    evidence.insert_factory("");
    evidence.insert_type("");
    evidence.insert_type("MysteryConnection");
    assert_eq!(evidence.factory_names.len(), 1);
    assert_eq!(evidence.type_names.len(), 1);

    let mut other = EmbeddedSqlReceiverEvidence::annotated_type("Other");
    other.merge(evidence);
    assert!(other.factory_names.contains("makeConnection"));
    assert!(other.type_names.contains("MysteryConnection"));
    assert!(other.type_names.contains("Other"));

    assert!(other.matches(&["makeConnection".to_owned()], &[]));
    assert!(other.matches(&[], &["Other".to_owned()]));
    assert!(!other.matches(&["unrelated".to_owned()], &["unrelated".to_owned()]));
    assert!(!other.matches(&[], &[]));
}
