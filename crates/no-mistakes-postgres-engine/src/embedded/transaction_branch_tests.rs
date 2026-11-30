use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn branch_selection_preserves_transaction_identity_and_reachable_sql() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/transaction-branches/selection.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["openTransaction".into()], &[]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 4);
    for (call, (owner_line, unconditional, expected)) in calls.iter().zip([
        (4, true, &["SELECT 2"][..]),
        (15, false, &["SELECT 4"][..]),
        (26, false, &["SELECT 7"][..]),
        (34, true, &["SELECT 5", "SELECT 6"][..]),
    ]) {
        assert!(call.executor_transaction_known, "{call:?}");
        assert!(call.transaction_id.is_some(), "{call:?}");
        assert_eq!(call.transaction_line, Some(owner_line), "{call:?}");
        assert_eq!(call.execution_unconditional, unconditional, "{call:?}");
        let mut sql: Vec<_> = call
            .statement_calls()
            .map(|row| row.into_owned().sql_text.expect("reachable SQL"))
            .collect();
        sql.sort_unstable();
        assert_eq!(sql, expected);
    }
}
