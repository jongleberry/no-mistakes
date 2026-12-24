use super::super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_idempotent_insert_catalog_facts_check_json_snapshot() {
    let cases = [
        ("replayed_catalog", "migration-catalog"),
        ("replayed_history", "migration-history"),
        ("replayed_partial", "migration-partial"),
        ("replayed_unmatched", "migration-unmatched"),
        ("named_constraint_inline", "named-inline"),
        ("named_constraint_catalog", "named-catalog"),
    ]
    .map(|(label, fixture)| {
        let root = rules_path("postgres-idempotent-insert", "fixture", fixture);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    assert_saved_fixture("postgres_idempotent_insert_catalog_facts", &cases);
}
