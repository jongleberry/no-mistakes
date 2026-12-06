use super::{index_owner, opaque_index};
use crate::migration::extract_migration_facts;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};

fn state_from_sql(sql: &str) -> SchemaState {
    let mut facts = extract_migration_facts(sql);
    facts.set_path(std::path::PathBuf::from("01.sql"));
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn opaque_index_marks_known_owner_or_all_defined_relations_unknown() {
    let mut state = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer);
        CREATE INDEX items_idx ON public.items (id);
        CREATE TABLE public.other (id integer);
        "#,
    );
    let known = SqlQualifiedName {
        schema: None,
        name: "items_idx".into(),
    };
    assert_eq!(
        index_owner(&state, &known),
        Some(("public".into(), "items".into()))
    );
    let prov = SchemaProvenance::new("01.sql", 10);
    opaque_index(&mut state, &known, "opaque index change", &prov);
    assert!(!state
        .relation("public", "items")
        .unwrap()
        .coverage
        .indexes
        .is_proven());
    assert!(state
        .relation("public", "other")
        .unwrap()
        .coverage
        .indexes
        .is_proven());

    let missing = SqlQualifiedName {
        schema: Some("public".into()),
        name: "missing_idx".into(),
    };
    assert_eq!(index_owner(&state, &missing), None);
    opaque_index(&mut state, &missing, "opaque missing index", &prov);
    assert!(!state
        .relation("public", "other")
        .unwrap()
        .coverage
        .indexes
        .is_proven());
}
