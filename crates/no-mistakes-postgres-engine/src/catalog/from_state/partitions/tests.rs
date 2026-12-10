use super::{PartitionFacts, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn caught_table_ddl_keeps_both_partition_memberships_possible() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/do-table-rollback.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("do-table-rollback.sql", &facts)]);
    let partitions = PartitionFacts::from_state(&state);
    for table in ["dropped_events", "detached_events"] {
        let child = state.relation("public", &format!("{table}_archive")).unwrap();
        assert!(child.coverage.partitions.allows_only_removal(), "{table}");
        let parent = state.relation("public", table).unwrap();
        assert_eq!(partitions.default_only(parent), (None, None), "{table}");
    }
}

#[test]
fn definite_server_cleanup_removes_partitions_after_a_possible_drop() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/server-cleanup.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("server-cleanup.sql", &facts)]);
    assert!(state.relation("public", "events_archive").is_none());
    assert!(state.relation("public", "archived_events").is_none());
    assert!(state.relation("public", "renamed_archive").is_some());
    let partitions = PartitionFacts::from_state(&state);
    for (table, expected) in [("events", Some(true)), ("renamed_events", None)] {
        let parent = state.relation("public", table).unwrap();
        assert_eq!(partitions.default_only(parent), (expected, expected), "{table}");
    }
}
