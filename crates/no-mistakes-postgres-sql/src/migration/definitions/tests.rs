use super::Event;

#[test]
fn only_cascading_domain_operator_class_and_operator_family_drops_reset_tracking() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/cascading-definition-drops.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert_eq!(
        facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::Reset))
            .count(),
        3
    );
}

#[test]
fn cascading_view_and_extension_drops_reset_definition_tracking() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0003.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert_eq!(
        facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::Reset))
            .count(),
        2
    );
}

#[test]
fn alter_function_is_positioned_after_a_procedural_barrier() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0017-domain-drop.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert!(matches!(
        facts.definition_events.as_slice(),
        [.., Event::Create { line: 5, .. }, Event::Reset]
    ));
}

#[test]
fn identity_changes_in_saved_migrations_are_explicit_barriers() {
    let fixtures = [
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0014-view-schema-move.sql"
        )), 2),
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0015-drop-partition-parent.sql"
        )), 1),
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0016-type-rename.sql"
        )), 1),
    ];
    for (sql, expected_resets) in fixtures {
        let facts = crate::migration::extract_migration_facts(sql);
        assert!(facts.unanalyzable_statements.is_empty(), "{sql}");
        let resets = facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::Reset))
            .count();
        assert_eq!(resets, expected_resets, "{sql}");
    }
}
