use super::catalog_type_is_first;
use crate::schema_state::{SchemaState, SqlQualifiedName};

#[test]
fn catalog_type_is_first_respects_explicit_schema_and_search_path_order() {
    let mut state = SchemaState::default();
    let qualified_pg = SqlQualifiedName {
        schema: Some("pg_catalog".into()),
        name: "int4".into(),
    };
    assert!(catalog_type_is_first(&state, &qualified_pg));

    let qualified_app = SqlQualifiedName {
        schema: Some("app".into()),
        name: "int4".into(),
    };
    assert!(!catalog_type_is_first(&state, &qualified_app));

    let bare_int4 = SqlQualifiedName {
        schema: None,
        name: "int4".into(),
    };
    state.search_path = vec!["pg_temp".into(), "pg_catalog".into(), "public".into()];
    assert!(catalog_type_is_first(&state, &bare_int4));

    state.search_path = vec!["public".into(), "pg_catalog".into()];
    assert!(!catalog_type_is_first(&state, &bare_int4));

    state.search_path = vec!["public".into()];
    assert!(catalog_type_is_first(&state, &bare_int4));
}
