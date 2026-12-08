use crate::migration::extract_migration_facts;
use crate::SchemaState;

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn unqualified_drop_table_records_only_under_unambiguous_search_path() {
    let default_path = replay("DROP TABLE legacy_tbl;");
    assert!(default_path
        .dropped_tables
        .contains_key(&("public".into(), "legacy_tbl".into())));

    let custom_single = replay("SET search_path TO app, pg_temp;\nDROP TABLE legacy_tbl;");
    assert!(custom_single
        .dropped_tables
        .contains_key(&("app".into(), "legacy_tbl".into())));

    let multi_schema = replay("SET search_path TO app, public;\nDROP TABLE legacy_tbl;");
    assert!(
        !multi_schema
            .dropped_tables
            .iter()
            .any(|((_, name), _)| name == "legacy_tbl"),
        "{:?}",
        multi_schema.dropped_tables
    );

    let with_user = replay("SET search_path TO \"$user\", public;\nDROP TABLE legacy_tbl;");
    assert!(
        !with_user
            .dropped_tables
            .iter()
            .any(|((_, name), _)| name == "legacy_tbl"),
        "{:?}",
        with_user.dropped_tables
    );
}

#[test]
fn rename_relation_tracks_old_tables_and_clears_reused_names() {
    let renamed = replay(
        "
        CREATE TABLE old_tbl (id bigint PRIMARY KEY);
        DROP TABLE reused_tbl;
        ALTER TABLE old_tbl RENAME TO reused_tbl;
        ",
    );
    assert!(renamed
        .dropped_tables
        .contains_key(&("public".into(), "old_tbl".into())));
    assert!(!renamed
        .dropped_tables
        .contains_key(&("public".into(), "reused_tbl".into())));

    let view_rename = replay(
        "
        CREATE VIEW old_view AS SELECT 1 AS id;
        DROP TABLE reused_tbl;
        ALTER TABLE old_view RENAME TO reused_tbl;
        ",
    );
    assert!(!view_rename
        .dropped_tables
        .contains_key(&("public".into(), "old_view".into())));
    assert!(!view_rename
        .dropped_tables
        .contains_key(&("public".into(), "reused_tbl".into())));

    let unknown_rename = replay("DROP TABLE bar;\nALTER TABLE missing_tbl RENAME TO bar;");
    assert!(!unknown_rename
        .dropped_tables
        .contains_key(&("public".into(), "bar".into())));
}

#[test]
fn uncertain_recreation_invalidates_dropped_table_markers() {
    let dynamic_do = replay(
        "
        DROP TABLE foo;
        DO $$ BEGIN EXECUTE 'CREATE TABLE foo (id int)'; END $$;
        ",
    );
    assert!(
        dynamic_do.dropped_tables.is_empty(),
        "{:?}",
        dynamic_do.dropped_tables
    );

    let unknown_path_create = replay(
        "
        DROP TABLE foo;
        SET search_path TO foo_func();
        CREATE TABLE foo (id int);
        ",
    );
    assert!(
        !unknown_path_create
            .dropped_tables
            .iter()
            .any(|((_, name), _)| name == "foo"),
        "{:?}",
        unknown_path_create.dropped_tables
    );

    let ambiguous_if_not_exists = replay(
        "
        DROP TABLE foo;
        SET search_path TO foo_func();
        CREATE TABLE foo (id int);
        SET search_path TO public;
        CREATE TABLE IF NOT EXISTS foo (id int);
        ",
    );
    assert!(
        !ambiguous_if_not_exists
            .dropped_tables
            .contains_key(&("public".into(), "foo".into())),
        "{:?}",
        ambiguous_if_not_exists.dropped_tables
    );

    let provenance = replay("DROP TABLE legacy_tbl;")
        .dropped_tables
        .values()
        .next()
        .expect("dropped table provenance")
        .clone();
    let mut state = SchemaState::default();
    super::record_rename(
        &mut state,
        &("public".into(), "v_old".into()),
        &("public".into(), "v_new".into()),
        crate::schema_state::SchemaRelationKind::View,
        &provenance,
    );
    super::record_rename(
        &mut state,
        &("pg_temp".into(), "t_old".into()),
        &("pg_temp".into(), "t_new".into()),
        crate::schema_state::SchemaRelationKind::Table,
        &provenance,
    );
    assert!(
        state.dropped_tables.is_empty(),
        "{:?}",
        state.dropped_tables
    );
}
