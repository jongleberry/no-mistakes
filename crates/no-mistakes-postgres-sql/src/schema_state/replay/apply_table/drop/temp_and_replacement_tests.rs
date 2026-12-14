use super::drop_table;
use super::is_proven_absent;
use super::review_tests::{dropped, replay};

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

#[test]
fn unconditional_if_not_exists_temp_create_clears_conditional_drop_shadow_marker() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/temp_drop_recreate_if_not_exists.sql"
    ));
    let mut state = replay(sql);
    assert!(!state
        .opaque_statements
        .iter()
        .any(|gap| gap.target == Some(("public".into(), "item_view".into()))));
    assert!(state.relation("public", "item_view").is_none());
    assert!(state
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    let items = crate::schema_state::SqlQualifiedName {
        schema: None,
        name: "items".into(),
    };
    assert!(!is_proven_absent(&state, &items));
    drop_table(
        &mut state,
        &items,
        false,
        false,
        &crate::SchemaProvenance::new("01.sql", 12),
    );
    assert!(dropped(&state, "public", "items"));
}

#[test]
fn conditional_drop_table_against_temp_view_preserves_temp_shadowing() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/temp_drop_wrong_object_view.sql"
    ));
    let mut state = replay(sql);
    assert!(!state
        .opaque_statements
        .iter()
        .any(|gap| gap.target == Some(("public".into(), "item_view".into()))));
    assert!(state.relation("public", "item_view").is_none());
    assert!(state
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    let items = crate::schema_state::SqlQualifiedName {
        schema: None,
        name: "items".into(),
    };
    assert!(!is_proven_absent(&state, &items));
    drop_table(
        &mut state,
        &items,
        false,
        false,
        &crate::SchemaProvenance::new("01.sql", 12),
    );
    assert!(dropped(&state, "public", "items"));
}

#[test]
fn on_commit_drop_if_not_exists_preserves_temp_absence_after_commit() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/temp_if_not_exists_on_commit_drop.sql"
    ));
    let before_commit = sql.split("-- before_commit").next().unwrap();
    let mid = replay(before_commit);
    assert!(!mid
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(mid
        .relation("public", "tx_items")
        .unwrap()
        .coverage
        .columns
        .is_proven());

    let after = replay(sql);
    assert!(!after
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(!after
        .relation("public", "tx_items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn on_commit_drop_clears_on_drop_and_relocates_across_temp_rename() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/temp_on_commit_drop_reused_name.sql"
    ));
    let state = replay(sql);
    assert!(state
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(!state
        .relation("public", "moved_items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}
