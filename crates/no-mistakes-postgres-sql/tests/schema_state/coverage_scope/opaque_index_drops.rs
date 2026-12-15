use super::{load_sql_files, replay};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SchemaState};

#[test]
fn opaque_index_facts_drop_can_reach_a_later_binding() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture");
    let loaded = load_sql_files(&fixture, &["final-index-fallback.sql"]);
    let replay = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let relation = replay
        .relation("public", "readers")
        .expect("fallback relation");
    assert!(!relation.coverage.indexes.is_proven());
    assert!(relation.coverage.columns.is_proven());
}

#[test]
fn opaque_index_facts_conditional_drop_without_an_owner_leaves_a_global_gap() {
    let state = replay("conditional_index_drop_unknown_owner.sql");
    let [gap] = state.opaque_statements.as_slice() else {
        panic!("expected one coverage gap: {:?}", state.opaque_statements);
    };
    assert_eq!(gap.target, None);
    assert_eq!(gap.categories, Cat::ALL);
}

#[test]
fn opaque_index_facts_ambiguous_cascade_withholds_dependent_constraint_evidence() {
    let state = replay("ambiguous_index_drop_cascade.sql");
    let gap = state
        .opaque_statements
        .last()
        .expect("cascading index drop gap");
    assert_eq!(gap.target, None);
    assert_eq!(gap.categories, [Cat::Indexes, Cat::Constraints]);
    let subscriptions = state
        .relation("public", "subscriptions")
        .expect("dependent table");
    assert!(!subscriptions.coverage.constraints.is_proven());
    assert!(subscriptions.coverage.columns.is_proven());
}

#[test]
fn expression_dependency_invalidation_keeps_competing_index_drop_uncertain() {
    let state = replay("expression_dependency_index_drop_cascade.sql");
    let staging = state.relation("staging", "items").expect("staging table");
    assert!(!staging.coverage.indexes.is_proven());
    let public_items = state.relation("public", "items").expect("public table");
    assert!(!public_items.coverage.indexes.is_proven());
    let orders = state.relation("public", "orders").expect("dependent table");
    assert!(!orders.coverage.constraints.is_proven());
    let gap = state
        .opaque_statements
        .last()
        .expect("competing index drop gap");
    assert_eq!(gap.target, None);
    assert_eq!(gap.categories, [Cat::Indexes, Cat::Constraints]);
}
