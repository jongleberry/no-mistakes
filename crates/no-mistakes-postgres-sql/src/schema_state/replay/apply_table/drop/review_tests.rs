use super::{drop_table, is_proven_absent};
use crate::migration::extract_migration_facts;
use crate::{SchemaProvenance, SchemaState};

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn direct_unqualified_create_invalidates_fallback_schema_markers_while_qualified_stays_exact() {
    let unqualified = replay(
        "
        CREATE TABLE public.items (id int);
        ALTER TABLE public.items RENAME TO retired;
        SET search_path TO staging, public;
        CREATE TABLE IF NOT EXISTS items (id int);
        ",
    );
    assert!(!unqualified
        .dropped_tables
        .contains_key(&("public".into(), "items".into())));

    let qualified = replay(
        "
        CREATE TABLE public.items (id int);
        ALTER TABLE public.items RENAME TO retired;
        SET search_path TO staging, public;
        CREATE TABLE IF NOT EXISTS staging.items (id int);
        ",
    );
    assert!(qualified
        .dropped_tables
        .contains_key(&("public".into(), "items".into())));
}

#[test]
fn ambiguous_unqualified_rename_invalidates_all_candidate_destination_schemas() {
    let unqualified = replay(
        "
        CREATE TABLE app.dest (id int);
        ALTER TABLE app.dest RENAME TO retired;
        CREATE TABLE public.src (id int);
        SET search_path TO app, public;
        ALTER TABLE src RENAME TO dest;
        ",
    );
    assert!(!unqualified
        .dropped_tables
        .contains_key(&("app".into(), "dest".into())));

    let qualified = replay(
        "
        CREATE TABLE app.dest (id int);
        ALTER TABLE app.dest RENAME TO retired;
        CREATE TABLE public.src (id int);
        SET search_path TO app, public;
        ALTER TABLE public.src RENAME TO dest;
        ",
    );
    assert!(qualified
        .dropped_tables
        .contains_key(&("app".into(), "dest".into())));
}

#[test]
fn ambiguous_conditional_rename_invalidates_all_candidate_destination_schemas() {
    let unqualified = replay(
        "
        SET search_path TO app;
        DROP TABLE items;
        SET search_path TO app, public;
        CREATE TABLE public.legacy (id int);
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE legacy RENAME TO items;
            END IF;
        END $$;
        ",
    );
    assert!(!unqualified
        .dropped_tables
        .contains_key(&("app".into(), "items".into())));

    let qualified = replay(
        "
        SET search_path TO app;
        DROP TABLE items;
        SET search_path TO app, public;
        CREATE TABLE public.legacy (id int);
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE public.legacy RENAME TO items;
            END IF;
        END $$;
        ",
    );
    assert!(qualified
        .dropped_tables
        .contains_key(&("app".into(), "items".into())));
}

#[test]
fn conditional_temp_table_rename_suppresses_persistent_drop_until_discard() {
    let suppressed = replay(
        "
        CREATE TEMP TABLE staging (id int);
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE pg_temp.staging RENAME TO orders;
            END IF;
        END $$;
        DROP TABLE orders;
        ",
    );
    let orders = crate::schema_state::SqlQualifiedName {
        schema: None,
        name: "orders".into(),
    };
    assert!(!suppressed
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));
    assert!(!is_proven_absent(&suppressed, &orders));

    let mut after_discard = replay(
        "
        CREATE TEMP TABLE staging (id int);
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE pg_temp.staging RENAME TO orders;
            END IF;
        END $$;
        DISCARD ALL;
        ",
    );
    drop_table(
        &mut after_discard,
        &orders,
        false,
        false,
        &SchemaProvenance::new("01.sql", 8),
    );
    assert!(after_discard
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));
    assert!(is_proven_absent(&after_discard, &orders));
}
