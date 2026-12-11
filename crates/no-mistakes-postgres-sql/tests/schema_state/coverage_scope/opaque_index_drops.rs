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
