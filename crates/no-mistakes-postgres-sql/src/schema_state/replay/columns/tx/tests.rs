use super::{ReplayContext, SchemaState, TxState};
use crate::migration::extract_migration_facts;
use crate::schema_state::SqlSchemaEventKind;

const LOCAL_PATH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/postgres/schema-state/edge-cases/do_local_search_path.sql"
));

#[test]
fn commit_only_transactions_avoid_snapshots_but_keep_local_path_scope() {
    let facts = extract_migration_facts(LOCAL_PATH);
    let mut tx = TxState::for_file(&facts.ddl_facts().schema_events);
    let mut state = SchemaState::default();
    let mut ctx = ReplayContext::default();

    tx.begin_implicit_do(&state, &ctx);
    assert!(tx.is_active());
    assert!(tx.rollback_snapshot.is_none());
    tx.end_implicit_do(&mut state, &mut ctx);
    assert!(!tx.is_active());
    tx.begin(&state, &ctx);
    assert!(tx.rollback_snapshot.is_none());
    tx.commit(&mut state, &mut ctx, true);
    assert!(tx.is_active());
    assert!(tx.rollback_snapshot.is_none());

    let result = SchemaState::from_named_files(&[("001.sql", &facts)]);
    assert!(result.relation("billing", "inside_do").is_some());
    assert!(result.relation("public", "after_do").is_some());
    assert!(result.relation("billing", "inside_tx_after_do").is_some());
    assert!(result.relation("public", "after_tx").is_some());
}

#[test]
fn late_rollback_keeps_snapshots_for_implicit_and_chained_transactions() {
    let facts = extract_migration_facts(LOCAL_PATH);
    // Inject a surviving event after migration extraction, which can remove
    // rolled-back DDL before replay.
    let mut events = facts.ddl_facts().schema_events.clone();
    events.last_mut().unwrap().kind = SqlSchemaEventKind::RollbackTransaction { chain: true };
    let mut tx = TxState::for_file(&events);
    let mut state = SchemaState::default();
    let mut ctx = ReplayContext::default();

    tx.begin_implicit_do(&state, &ctx);
    assert!(tx.rollback_snapshot.is_some());
    state.search_path.push("billing".into());
    ctx.ambiguous_names.insert("new_table".into());
    tx.unknown_path = true;
    tx.rollback(&mut state, &mut ctx, true);
    assert!(state.search_path.is_empty());
    assert!(ctx.ambiguous_names.is_empty());
    assert!(!tx.unknown_path);
    assert!(tx.rollback_snapshot.is_some());
    tx.commit(&mut state, &mut ctx, false);
    assert!(tx.rollback_snapshot.is_none());
}
