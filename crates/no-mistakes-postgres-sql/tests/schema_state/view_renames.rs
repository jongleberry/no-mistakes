use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::SchemaState;

#[test]
fn view_renames_change_identities_and_retain_dependents_and_indexes() {
    let loaded = load_sql_files(&fixture_dir("ddl-view-bindings"), &["6_view_renames.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["active_items", "materialized_items", "never_created"] {
        assert!(state.relation("public", name).is_none());
    }
    assert_eq!(
        state
            .relation("public", "current_items")
            .unwrap()
            .comment
            .as_deref(),
        Some("original")
    );
    let materialized = state
        .relation("public", "current_materialized_items")
        .unwrap();
    assert!(materialized.indexes["materialized_items_key"]
        .definition
        .contains("current_materialized_items"));
    let child = state
        .relation("public", "active_items_descendant")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(child
        .dependencies
        .contains(&("public".into(), "current_items".into())));
    assert!(!child.has_proven_definition());
    assert!(state.opaque_statements.is_empty());
}

#[test]
fn uncertain_view_renames_withhold_the_old_definitions() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-view-bindings"),
        &["7_uncertain_view_renames.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["conditional_view", "unknown_view", "unrelated_view"] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), name == "unrelated_view");
    }
}

fn state_from_sql(sql: &str) -> SchemaState {
    let mut facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    facts.set_path(std::path::PathBuf::from("01.sql"));
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn view_schema_moves_cte_shadows_index_allocation_and_trigger_syntax() {
    let skipped_moves = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer);
        CREATE VIEW public.stay AS SELECT id FROM public.items;
        CREATE VIEW public.collision AS SELECT id FROM public.items;
        CREATE SCHEMA app;
        CREATE VIEW app.stay AS SELECT id FROM public.items;
        CREATE VIEW public.moved AS SELECT id FROM public.items;
        ALTER VIEW public.stay RENAME TO collision;
        ALTER VIEW public.stay SET SCHEMA app;
        DO $cond$
        BEGIN
            IF random() < 0.5 THEN
                EXECUTE 'ALTER VIEW public.moved SET SCHEMA app';
            END IF;
        END
        $cond$;
        ALTER VIEW public.missing_v SET SCHEMA app;
        "#,
    );
    assert!(skipped_moves.relation("public", "stay").is_some());
    assert!(!skipped_moves
        .relation("public", "moved")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(!skipped_moves
        .relation("public", "items")
        .unwrap()
        .coverage
        .indexes
        .is_proven());

    let cte_shadow = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer);
        CREATE TABLE public.extra (id integer);
        CREATE VIEW public.shadowed AS
        SELECT id FROM items
        UNION ALL
        SELECT sub.id FROM (WITH items AS (SELECT id FROM public.extra) SELECT id FROM items) AS sub;
        "#,
    );
    let view = cte_shadow
        .relation("public", "shadowed")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_definition());

    let index_view_collision = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer);
        CREATE INDEX items_existing_idx ON public.items (id);
        CREATE FUNCTION public.audit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
        CREATE TRIGGER items_audit AFTER INSERT ON public.items FOR EACH ROW EXECUTE FUNCTION public.audit();
        CREATE VIEW public.items_id_idx AS SELECT id FROM public.items;
        DO $cond$
        BEGIN
            IF random() < 0.5 THEN
                EXECUTE 'COMMENT ON INDEX public.items_existing_idx IS ''note''';
                EXECUTE 'DROP VIEW public.items_id_idx';
            END IF;
        END
        $cond$;
        CREATE INDEX ON public.items (id);
        "#,
    );
    let items = index_view_collision.relation("public", "items").unwrap();
    assert!(!items.coverage.indexes.is_proven());
    let trigger = &items.triggers["items_audit"];
    assert_eq!(trigger.syntax().table_name.to_string(), "public.items");
}
