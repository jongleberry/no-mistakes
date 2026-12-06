use super::{invalidate_relation_cascade, invalidate_untracked_type_routines};
use crate::migration::extract_migration_facts;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use std::collections::BTreeSet;

fn replay_sql(sql: &str) -> SchemaState {
    let mut facts = extract_migration_facts(sql);
    facts.set_path(std::path::PathBuf::from("01.sql"));
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn invalidate_relation_cascade_and_untracked_type_routines_mark_matching_functions() {
    let mut state = replay_sql(
        r#"
        CREATE FUNCTION public.uses_candidate() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
        CREATE FUNCTION public.untouched() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
        "#,
    );
    let keys: Vec<_> = state.functions.keys().cloned().collect();
    let cand_fn = keys
        .iter()
        .find(|k| k.name == "uses_candidate")
        .unwrap()
        .clone();
    state
        .functions
        .get_mut(&cand_fn)
        .unwrap()
        .relation_dependencies
        .candidates
        .insert(SqlQualifiedName {
            schema: None,
            name: "missing_rel".into(),
        });

    let prov = SchemaProvenance::new("01.sql", 10);
    invalidate_relation_cascade(
        &mut state,
        &BTreeSet::from([("public".into(), "missing_rel".into())]),
        &prov,
    );
    assert!(!state.functions[&cand_fn].has_proven_definition());
    assert!(
        state.functions[&keys.iter().find(|k| k.name == "untouched").unwrap().clone()]
            .has_proven_definition()
    );

    let mut state2 = replay_sql(
        "CREATE FUNCTION public.uses_type() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;",
    );
    let fn2 = state2.functions.keys().next().unwrap().clone();
    state2
        .functions
        .get_mut(&fn2)
        .unwrap()
        .relation_dependencies
        .candidates
        .insert(SqlQualifiedName {
            schema: Some("app".into()),
            name: "missing_enum".into(),
        });
    invalidate_untracked_type_routines(
        &mut state2,
        &SqlQualifiedName {
            schema: None,
            name: "missing_enum".into(),
        },
        &prov,
    );
    assert!(!state2.functions[&fn2].has_proven_definition());
}

#[test]
fn drop_type_cascade_handles_partition_roots_and_untracked_dependents() {
    let strict_missing = replay_sql(
        r#"
        CREATE TABLE public.items (id integer);
        DROP TYPE public.missing_enum CASCADE;
        "#,
    );
    assert!(!strict_missing
        .relation("public", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());

    let if_exists_missing = replay_sql(
        r#"
        CREATE TABLE public.affected (c missing_enum);
        CREATE TABLE public.three_part (c db.app.custom_type);
        DROP TYPE IF EXISTS missing_enum CASCADE;
        "#,
    );
    assert!(!if_exists_missing
        .relation("public", "affected")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(if_exists_missing
        .relation("public", "three_part")
        .unwrap()
        .coverage
        .columns
        .is_proven());

    let partition_drop = replay_sql(
        r#"
        CREATE TYPE public.mood AS ENUM ('ok', 'bad');
        CREATE TABLE public.events (m public.mood) PARTITION BY LIST (m);
        DROP TYPE public.mood CASCADE;
        "#,
    );
    assert!(partition_drop.relation("public", "events").is_none());
}
