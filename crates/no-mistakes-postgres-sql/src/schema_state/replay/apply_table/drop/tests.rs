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
        true,
        &provenance,
    );
    super::record_rename(
        &mut state,
        &("pg_temp".into(), "t_old".into()),
        &("pg_temp".into(), "t_new".into()),
        crate::schema_state::SchemaRelationKind::Table,
        true,
        &provenance,
    );
    super::drop_table(
        &mut state,
        &crate::schema_state::SqlQualifiedName {
            schema: Some("pg_temp".into()),
            name: "temp_only".into(),
        },
        true,
        false,
        &provenance,
    );
    assert!(
        state.dropped_tables.is_empty(),
        "{:?}",
        state.dropped_tables
    );
}

#[test]
fn temp_drops_opaque_schema_renames_conditional_ddl_and_catalog_only_renames_keep_accurate_drops() {
    let temp_drop = replay("DROP TABLE IF EXISTS pg_temp.legacy_tbl;");
    assert!(
        temp_drop.dropped_tables.is_empty(),
        "{:?}",
        temp_drop.dropped_tables
    );

    let schema_restored = replay(
        "
        DROP TABLE public.items;
        ALTER SCHEMA public RENAME TO retired;
        ALTER SCHEMA incoming RENAME TO public;
        ",
    );
    assert!(
        schema_restored.dropped_tables.is_empty(),
        "{:?}",
        schema_restored.dropped_tables
    );

    let conditional_create = replay(
        "
        DROP TABLE public.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TABLE public.items (id int);
            END IF;
        END $$;
        ",
    );
    assert!(
        !conditional_create
            .dropped_tables
            .contains_key(&("public".into(), "items".into())),
        "{:?}",
        conditional_create.dropped_tables
    );

    let conditional_rename = replay(
        "
        DROP TABLE public.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE public.other RENAME TO items;
            END IF;
        END $$;
        ",
    );
    assert!(
        !conditional_rename
            .dropped_tables
            .contains_key(&("public".into(), "items".into())),
        "{:?}",
        conditional_rename.dropped_tables
    );

    let catalog_only_rename = replay("ALTER TABLE public.legacy RENAME TO current_items;");
    assert!(catalog_only_rename
        .dropped_tables
        .contains_key(&("public".into(), "legacy".into())));

    let temp_or_noop_rename = replay(
        "
        ALTER TABLE pg_temp.legacy RENAME TO current_items;
        ALTER TABLE public.same RENAME TO same;
        ",
    );
    assert!(
        temp_or_noop_rename.dropped_tables.is_empty(),
        "{:?}",
        temp_or_noop_rename.dropped_tables
    );
}

#[test]
fn narrows_opaque_drop_invalidation_to_destination_schemas_known_creates_and_live_sources() {
    let unrelated_schema_rename = replay(
        "
        DROP TABLE public.items;
        ALTER SCHEMA staging RENAME TO archive;
        ALTER SCHEMA public OWNER TO admin;
        ",
    );
    assert!(unrelated_schema_rename
        .dropped_tables
        .contains_key(&("public".into(), "items".into())));

    let conditional_cascade_drop = replay(
        "
        DROP TABLE public.legacy;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                DROP TABLE IF EXISTS public.scratch CASCADE;
            END IF;
        END $$;
        ",
    );
    assert!(conditional_cascade_drop
        .dropped_tables
        .contains_key(&("public".into(), "legacy".into())));

    let known_unqualified_create = replay(
        "
        SET search_path TO public;
        DROP TABLE archive.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TABLE items (id int);
            END IF;
        END $$;
        ",
    );
    assert!(known_unqualified_create
        .dropped_tables
        .contains_key(&("archive".into(), "items".into())));

    let uncertain_user_create = replay(
        "
        SET search_path TO \"$user\", public;
        DROP TABLE archive.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TABLE items (id int);
            END IF;
        END $$;
        ",
    );
    assert!(
        uncertain_user_create.dropped_tables.is_empty(),
        "{:?}",
        uncertain_user_create.dropped_tables
    );

    let guarded_absent_conditional_rename = replay(
        "
        DROP TABLE public.legacy;
        DROP TABLE public.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE IF EXISTS public.legacy RENAME TO items;
            END IF;
        END $$;
        ",
    );
    assert!(guarded_absent_conditional_rename
        .dropped_tables
        .contains_key(&("public".into(), "items".into())));

    let guarded_absent_direct_rename = replay(
        "
        DROP TABLE public.legacy;
        DROP TABLE public.items;
        ALTER TABLE IF EXISTS public.legacy RENAME TO items;
        ",
    );
    assert!(guarded_absent_direct_rename
        .dropped_tables
        .contains_key(&("public".into(), "items".into())));

    let guarded_catalog_only_conditional_rename = replay(
        "
        DROP TABLE public.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE IF EXISTS public.catalog_only RENAME TO items;
            END IF;
        END $$;
        ",
    );
    assert!(
        !guarded_catalog_only_conditional_rename
            .dropped_tables
            .contains_key(&("public".into(), "items".into())),
        "{:?}",
        guarded_catalog_only_conditional_rename.dropped_tables
    );

    let ambiguous_unqualified_rename = replay(
        "
        SET search_path TO app, public;
        CREATE TABLE public.legacy (id int);
        ALTER TABLE legacy RENAME TO renamed;
        ",
    );
    assert!(
        !ambiguous_unqualified_rename
            .dropped_tables
            .contains_key(&("public".into(), "legacy".into())),
        "{:?}",
        ambiguous_unqualified_rename.dropped_tables
    );

    let qualified_rename_under_multi_path = replay(
        "
        SET search_path TO app, public;
        CREATE TABLE public.legacy (id int);
        ALTER TABLE public.legacy RENAME TO renamed;
        ",
    );
    assert!(qualified_rename_under_multi_path
        .dropped_tables
        .contains_key(&("public".into(), "legacy".into())));

    let conditional_create_fallback_path = replay(
        "
        SET search_path TO staging, public;
        DROP TABLE public.items;
        DROP TABLE archive.items;
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TABLE items (id bigint);
            END IF;
        END $$;
        ",
    );
    assert!(
        !conditional_create_fallback_path
            .dropped_tables
            .contains_key(&("public".into(), "items".into())),
        "{:?}",
        conditional_create_fallback_path.dropped_tables
    );
    assert!(conditional_create_fallback_path
        .dropped_tables
        .contains_key(&("archive".into(), "items".into())));
}

#[test]
fn drop_schema_and_discard_temp_preserve_subsequent_drop_and_fallback_rename_tracking() {
    let drop_after_schema_drop = replay(
        "
        DROP SCHEMA retired CASCADE;
        SET search_path TO public;
        DROP TABLE orders;
        ",
    );
    assert!(drop_after_schema_drop
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let temp_suppressed = replay(
        "
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TEMP TABLE orders (id int);
            END IF;
        END $$;
        DROP TABLE orders;
        ",
    );
    assert!(!temp_suppressed
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let reset_by_discard = replay(
        "
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TEMP TABLE orders (id int);
            END IF;
        END $$;
        DISCARD ALL;
        DROP TABLE orders;
        ",
    );
    assert!(reset_by_discard
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let first = extract_migration_facts(
        "
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                CREATE TEMP TABLE orders (id int);
            END IF;
        END $$;
        ",
    );
    let second = extract_migration_facts("DROP TABLE orders;");
    let reset_across_files =
        SchemaState::from_named_files(&[("01.sql", &first), ("02.sql", &second)]);
    assert!(reset_across_files
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let fallback_rename = replay(
        "
        SET search_path TO app, public, pg_temp;
        DROP TABLE app.orders;
        CREATE TABLE public.orders (id int);
        ALTER TABLE orders RENAME TO orders_v2;
        ",
    );
    assert!(fallback_rename
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let unconfirmed_preceding_rename = replay(
        "
        SET search_path TO app, public, pg_temp;
        CREATE TABLE public.orders (id int);
        ALTER TABLE orders RENAME TO orders_v2;
        ",
    );
    assert!(!unconfirmed_preceding_rename
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));
}

#[test]
fn column_options_alter_preserves_dropped_tables_while_set_schema_clears() {
    let preserved = replay(
        "DROP TABLE public.gone; ALTER TABLE public.t ALTER COLUMN c SET (n_distinct = 1, n_distinct_inherited = 2); DROP TABLE orders;",
    );
    assert!(preserved
        .dropped_tables
        .contains_key(&("public".into(), "gone".into())));
    assert!(preserved
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let cleared =
        replay("DROP TABLE public.gone; ALTER TABLE public.t SET SCHEMA other; DROP TABLE orders;");
    assert!(!cleared
        .dropped_tables
        .contains_key(&("public".into(), "gone".into())));
    assert!(!cleared
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));
}
