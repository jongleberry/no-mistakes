use super::{drop_table, is_proven_absent};
use crate::migration::extract_migration_facts;
use crate::{SchemaProvenance, SchemaState};

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

fn dropped(state: &SchemaState, schema: &str, name: &str) -> bool {
    state
        .dropped_tables
        .contains_key(&(schema.into(), name.into()))
}

#[test]
fn execute_drop_with_a_caught_exception_preserves_possible_table_definition() {
    let state = replay(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/drop_caught_exception.sql"
    )));
    let key = ("public".into(), "items".into());
    assert!(state.possibly_removed_tables.contains(&key));
    assert!(state.relations[&key].primary_key.is_none());
}

#[test]
fn direct_unqualified_create_invalidates_fallback_schema_markers_while_qualified_stays_exact() {
    let unqualified = replay(
        "CREATE TABLE public.items (id int); ALTER TABLE public.items RENAME TO retired; SET search_path TO staging, public; CREATE TABLE IF NOT EXISTS items (id int);",
    );
    assert!(!dropped(&unqualified, "public", "items"));

    let qualified = replay(
        "CREATE TABLE public.items (id int); ALTER TABLE public.items RENAME TO retired; SET search_path TO staging, public; CREATE TABLE IF NOT EXISTS staging.items (id int);",
    );
    assert!(dropped(&qualified, "public", "items"));
}

#[test]
fn ambiguous_unqualified_rename_invalidates_all_candidate_destination_schemas() {
    let unqualified = replay(
        "CREATE TABLE app.dest (id int); ALTER TABLE app.dest RENAME TO retired; CREATE TABLE public.src (id int); SET search_path TO app, public; ALTER TABLE src RENAME TO dest;",
    );
    assert!(!dropped(&unqualified, "app", "dest"));

    let qualified = replay(
        "CREATE TABLE app.dest (id int); ALTER TABLE app.dest RENAME TO retired; CREATE TABLE public.src (id int); SET search_path TO app, public; ALTER TABLE public.src RENAME TO dest;",
    );
    assert!(dropped(&qualified, "app", "dest"));
}

#[test]
fn ambiguous_conditional_rename_invalidates_all_candidate_destination_schemas() {
    let unqualified = replay(
        "SET search_path TO app; DROP TABLE items; SET search_path TO app, public; CREATE TABLE public.legacy (id int); DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE legacy RENAME TO items; END IF; END $$;",
    );
    assert!(!dropped(&unqualified, "app", "items"));

    let qualified = replay(
        "SET search_path TO app; DROP TABLE items; SET search_path TO app, public; CREATE TABLE public.legacy (id int); DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE public.legacy RENAME TO items; END IF; END $$;",
    );
    assert!(dropped(&qualified, "app", "items"));
}

#[test]
fn conditional_temp_table_rename_suppresses_persistent_drop_until_discard() {
    let suppressed = replay(
        "CREATE TEMP TABLE staging (id int); DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE pg_temp.staging RENAME TO orders; END IF; END $$; DROP TABLE orders;",
    );
    let orders = crate::schema_state::SqlQualifiedName {
        schema: None,
        name: "orders".into(),
    };
    assert!(!dropped(&suppressed, "public", "orders"));
    assert!(!is_proven_absent(&suppressed, &orders));

    let mut after_discard = replay(
        "CREATE TEMP TABLE staging (id int); DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE pg_temp.staging RENAME TO orders; END IF; END $$; DISCARD ALL;",
    );
    drop_table(
        &mut after_discard,
        &orders,
        false,
        false,
        &SchemaProvenance::new("01.sql", 8),
    );
    assert!(dropped(&after_discard, "public", "orders"));
    assert!(is_proven_absent(&after_discard, &orders));
}

#[test]
fn unqualified_temp_rename_preserves_persistent_drop_markers() {
    let direct = replay(
        "
        DROP TABLE IF EXISTS public.orders;
        CREATE TEMP TABLE staging (id int);
        ALTER TABLE staging RENAME TO orders;
        ",
    );
    assert!(direct
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let conditional = replay(
        "
        DROP TABLE IF EXISTS public.orders;
        CREATE TEMP TABLE staging (id int);
        DO $$ BEGIN
            IF pg_is_in_recovery() THEN
                ALTER TABLE staging RENAME TO orders;
            END IF;
        END $$;
        ",
    );
    assert!(conditional
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));

    let shadowed_by_persistent = replay(
        "
        SET search_path TO public, pg_temp;
        DROP TABLE public.orders;
        CREATE TEMP TABLE staging (id int);
        ALTER TABLE staging RENAME TO orders;
        ",
    );
    assert!(!shadowed_by_persistent
        .dropped_tables
        .contains_key(&("public".into(), "orders".into())));
}

#[test]
fn ambiguous_rename_preserves_drop_markers_in_schemas_past_resolved_source() {
    let state = replay(
        "
        SET search_path TO app, public, archive;
        DROP TABLE app.dest;
        DROP TABLE archive.dest;
        CREATE TABLE public.src (id int);
        ALTER TABLE src RENAME TO dest;
        ",
    );
    assert!(!state
        .dropped_tables
        .contains_key(&("app".into(), "dest".into())));
    assert!(state
        .dropped_tables
        .contains_key(&("archive".into(), "dest".into())));
}

#[test]
fn qualified_view_rename_preserves_other_schema_drop_markers() {
    let state = replay(
        "
        DROP TABLE app.target;
        CREATE VIEW public.src AS SELECT 1;
        SET search_path TO app, public;
        ALTER VIEW public.src RENAME TO target;
        ",
    );
    assert!(state
        .dropped_tables
        .contains_key(&("app".into(), "target".into())));
}

#[test]
fn conditional_pg_temp_create_suppresses_persistent_drop() {
    let state = replay(
        "CREATE TABLE public.billing (id bigint); CREATE TEMP TABLE stage (id int); DO $$ BEGIN IF random() < 0.5 THEN CREATE TABLE pg_temp.orders (id int); CREATE TABLE IF NOT EXISTS pg_temp.stage (id int); END IF; END $$; DROP TABLE orders; DROP TABLE archived_orders;",
    );
    let orders = crate::schema_state::SqlQualifiedName {
        schema: None,
        name: "orders".into(),
    };
    assert!(!dropped(&state, "public", "orders"));
    assert!(!is_proven_absent(&state, &orders));
    assert!(dropped(&state, "public", "archived_orders"));
    assert!(state
        .relation("public", "billing")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|s| s.target == Some(("pg_temp".into(), "stage".into()))));
    assert!(state.opaque_statements.iter().all(|s| s.target.is_some()));
}

#[test]
fn unknown_path_unqualified_create_suppresses_persistent_drop() {
    let state = replay(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN SET search_path TO app; END IF; END $$; CREATE TABLE stage_orders (id int); ALTER TABLE src RENAME TO renamed_direct; DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE src RENAME TO renamed_cond; CREATE TABLE extra_tbl (id int); CREATE TEMP TABLE temp_only (id int); END IF; END $$; SET search_path TO public; DROP TABLE stage_orders; DROP TABLE archived_orders;",
    );
    assert!(!dropped(&state, "public", "stage_orders"));
    assert!(dropped(&state, "public", "archived_orders"));

    let renamed = replay(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN CREATE TEMP TABLE staging (id int); END IF; END $$; ALTER TABLE staging RENAME TO orders; DROP TABLE orders;",
    );
    assert!(!dropped(&renamed, "public", "orders"));
}

#[test]
fn parent_cascade_removes_an_uncertain_descendant_with_no_remaining_replacement() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/drop-overlapping-inheritance-replacement.sql"
    ));
    let state = replay(sql);
    for table in ["archive_parent", "archive_child", "events_archive"] {
        assert!(state.relation("public", table).is_none(), "{table}");
        assert!(dropped(&state, "public", table), "{table}");
    }
}

#[test]
fn possible_temp_drop_marks_later_unqualified_permanent_target_uncertain() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/temp_drop_shadow_reconcile.sql"
    ));
    let state = replay(sql);
    let items = state.relation("public", "items").unwrap();
    assert!(!items.coverage.columns.is_proven());
    let staged = state.relation("public", "staged").unwrap();
    assert!(!staged.coverage.columns.is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|gap| gap.target == Some(("public".into(), "item_view".into()))));
}

#[test]
fn multi_wrapper_drop_indexes_wrappers_for_definite_and_conditional_cascades() {
    let definite = replay(
        "CREATE FOREIGN DATA WRAPPER w1;
         CREATE FOREIGN DATA WRAPPER w2;
         CREATE SERVER s1 FOREIGN DATA WRAPPER w1;
         CREATE FOREIGN TABLE public.t1 (id integer) SERVER s1;
         DO $$ BEGIN IF current_setting('app.alt', true) = 'yes' THEN
             DROP SERVER s1 CASCADE;
             CREATE SERVER s1 FOREIGN DATA WRAPPER w2;
         END IF; END $$;
         DROP FOREIGN DATA WRAPPER w1, w2 CASCADE;",
    );
    assert!(!definite.foreign_servers.contains_key("s1"));
    assert!(definite.relation("public", "t1").is_none());

    let conditional = replay(
        "CREATE FOREIGN DATA WRAPPER w1;
         CREATE FOREIGN DATA WRAPPER w2;
         CREATE SERVER s1 FOREIGN DATA WRAPPER w1;
         CREATE FOREIGN TABLE public.t1 (id integer) SERVER s1;
         DO $$ BEGIN IF current_setting('app.drop_fdw', true) = 'yes' THEN
             DROP FOREIGN DATA WRAPPER w1, w2 CASCADE;
         END IF; END $$;",
    );
    assert!(conditional.foreign_servers.contains_key("s1"));
    assert!(
        conditional
            .relation("public", "t1")
            .unwrap()
            .possibly_absent
    );
}
