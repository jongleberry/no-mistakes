use super::REASON;
use crate::migration::extract_migration_facts;
use crate::schema_state::SchemaState;

fn replay(path: &str, sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[(path, &facts)])
}

#[test]
fn conditional_index_drops_preserve_unrelated_index_and_constraint_proof() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/dependent-index-drops.sql"
    ));
    let state = replay("dependent-index-drops.sql", sql);
    let parent = state.relation("public", "shipments").unwrap();
    assert!(!parent.indexes["shipments_label_idx"].proven);
    assert!(!parent.indexes["shipments_region_idx"].proven);
    assert!(parent.indexes["shipments_kept_idx"].proven);
    assert!(parent.coverage.index_removals_only());
    assert!(parent.coverage.indexes.is_mutation_unknown());
    let child = state.relation("public", "shipments_north").unwrap();
    assert_eq!(child.indexes.len(), 2);
    assert!(child.indexes.values().all(|index| !index.proven));
    let bookings = state.relation("public", "bookings").unwrap();
    assert!(!bookings.coverage.constraints.is_proven());
    assert!(bookings.coverage.indexes.is_proven());
    assert!(state
        .relation("public", "volunteers")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn conditional_index_drops_keep_fallback_for_an_unresolved_reference() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/dependent-index-drops-unresolved-reference.sql"
    ));
    let state = replay("dependent-index-drops-unresolved-reference.sql", sql);
    let gap = state.opaque_statements.last().unwrap();
    assert_eq!(gap.reason, REASON);
    assert_eq!(gap.target, None);
}

#[test]
fn conditional_index_drops_leave_a_proven_attachment_in_place() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/dependent-index-drops-attached.sql"
    ));
    let state = replay("dependent-index-drops-attached.sql", sql);
    let child = state.relation("public", "shipments_north").unwrap();
    assert!(child.indexes["shipments_north_label_idx"].proven);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
}
