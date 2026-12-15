use super::catalogs::CatalogBase;
use super::{has_history, Catalogs};
use no_mistakes_postgres_engine::{SqlWriteColumns, SqlWriteFact};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::sync::Arc;

fn add(
    bare: &str,
    schemas: Option<&[&str]>,
    retired: &[&str],
    column: &str,
) -> crate::no_generated_column_writes::catalog::UnresolvedAdd {
    crate::no_generated_column_writes::catalog::UnresolvedAdd {
        bare: bare.to_owned(),
        missing_baseline: false,
        replayed_bare: false,
        schemas: schemas.map(|list| list.iter().map(|s| (*s).to_owned()).collect()),
        retired_schemas: retired.iter().map(|s| (*s).to_owned()).collect(),
        column: column.to_owned(),
        generated: true,
    }
}

fn write(
    table: &str,
    columns: SqlWriteColumns,
    column_keys: Option<Vec<&str>>,
    default_values: bool,
) -> SqlWriteFact {
    SqlWriteFact {
        table: table.to_owned(),
        columns,
        line: 1,
        column: 1,
        column_keys: column_keys.map(|k| k.into_iter().map(str::to_owned).collect()),
        self_assignment_only: false,
        positional_defaults: Vec::new(),
        default_values,
    }
}

#[test]
fn unresolved_add_matches_qualified_scoped_ordered_and_write_column_shapes() {
    assert!(!has_history(&Default::default()));
    let mut base = CatalogBase::default();
    base.known_tables.insert("pg_temp.other".into(), true);
    base.known_tables.insert("app.items".into(), true);
    base.known_tables.insert("plain".into(), true);
    base.unresolved_adds
        .push(add("items", Some(&["app", "public"]), &["app"], "g"));
    let base = Arc::new(base);

    let no_path = Catalogs {
        base: Arc::clone(&base),
        search_path: None,
    };
    assert!(!no_path.has_unresolved_add_for(&write(
        "pg_temp.items",
        SqlWriteColumns::All,
        None,
        false
    )));
    assert!(!no_path.has_unresolved_add_for(&write(
        "app.items",
        SqlWriteColumns::All,
        None,
        false
    )));
    assert!(no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::All,
        None,
        false
    )));
    assert!(no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::Named(vec!["G".into()]),
        None,
        false
    )));
    assert!(no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::Named(vec!["x".into()]),
        Some(vec!["g"]),
        false
    )));
    assert!(!no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::Positional(Some(0)),
        None,
        false
    )));
    assert!(!no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::Positional(None),
        None,
        true
    )));
    assert!(no_path.has_unresolved_add_for(&write(
        "public.items",
        SqlWriteColumns::Positional(Some(2)),
        None,
        false
    )));

    let ordered = Catalogs {
        base: Arc::clone(&base),
        search_path: Some(SqlCreationNamespace::Ordered(vec![
            "pg_temp".into(),
            "public".into(),
        ])),
    };
    let pg_write = write("other", SqlWriteColumns::All, None, false);
    assert!(!ordered.has_unresolved_add_for(&pg_write));
    assert!(ordered.has_unresolved_add_for(&write("items", SqlWriteColumns::All, None, false)));

    let ordered_app = Catalogs {
        base: Arc::clone(&base),
        search_path: Some(SqlCreationNamespace::Ordered(vec!["app".into()])),
    };
    assert!(!ordered_app.has_unresolved_add_for(&write(
        "items",
        SqlWriteColumns::All,
        None,
        false
    )));

    let mut bare_base = (*base).clone();
    bare_base.unresolved_adds = vec![add("plain", None, &["retired"], "g")];
    let bare_cat = Catalogs {
        base: Arc::new(bare_base),
        search_path: Some(SqlCreationNamespace::Single("public".into())),
    };
    assert!(bare_cat.has_unresolved_add_for(&write("plain", SqlWriteColumns::All, None, false)));

    let open_base = CatalogBase {
        unresolved_adds: vec![add("items", None, &["app"], "g")],
        ..Default::default()
    };
    let open_ordered = Catalogs {
        base: Arc::new(open_base),
        search_path: Some(SqlCreationNamespace::Ordered(vec![
            "app".into(),
            "public".into(),
        ])),
    };
    assert!(open_ordered.has_unresolved_add_for(&write(
        "items",
        SqlWriteColumns::All,
        None,
        false
    )));
}

#[test]
fn generated_column_possible_drop_leaves_ordered_targets_uncertain() {
    use crate::no_generated_column_writes::catalog;
    let file = no_mistakes_postgres_sql::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/replacements.sql"
    )));
    let tables = catalog::live_tables(&[&file], &Default::default());
    let options = crate::no_generated_column_writes::Policy::default();
    let mut catalogs = Catalogs::build(&tables, &options);
    for schemas in [["app", "public"], ["public", "app"]] {
        let path = SqlCreationNamespace::Ordered(schemas.map(String::from).to_vec());
        assert_eq!(catalogs.scoped_target("shifted", &path), None);
    }
    let one = SqlCreationNamespace::Ordered(vec!["missing".into(), "app".into()]);
    assert_eq!(
        catalogs.scoped_target("shifted", &one).as_deref(),
        Some("app.shifted")
    );
    assert!(catalogs.catalog.get_exact("public.shifted").is_some());
    assert!(catalogs.catalog.get_exact("app.shifted").is_none());
    catalogs.search_path = Some(SqlCreationNamespace::Ordered(vec![
        "public".into(),
        "app".into(),
    ]));
    let common = catalogs.metadata(&catalogs.catalog, "agree").unwrap();
    assert!(common.generated.contains("g"));
    assert!(catalogs.metadata(&catalogs.catalog, "off_path").is_none());
    let off_path = write(
        "off_path",
        SqlWriteColumns::Named(vec!["g".into()]),
        None,
        false,
    );
    assert!(!catalogs.uncertain_write_target(&catalogs.catalog, &off_path));
}

#[test]
fn generated_column_paths_include_bare_candidates_and_retire_provisional_adds() {
    use crate::no_generated_column_writes::catalog;
    let file = no_mistakes_postgres_sql::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/replacements.sql"
    )));
    let tables = catalog::live_tables(&[&file], &Default::default());
    let options = crate::no_generated_column_writes::Policy::default();
    let mut catalogs = Catalogs::build(&tables, &options);
    for key in ["occupied", "occupied_later"] {
        assert_eq!(catalogs.ordered_creations[key], ["audit"]);
    }
    let update = write(
        "provisional",
        SqlWriteColumns::Named(vec!["g".into()]),
        None,
        false,
    );
    assert!(catalogs.has_unresolved_add_for(&update));
    for (path, definite) in [
        (vec!["audit", "public", "app"], false),
        (vec!["public", "app"], true),
    ] {
        catalogs.search_path = Some(SqlCreationNamespace::Ordered(
            path.into_iter().map(String::from).collect(),
        ));
        assert_eq!(
            catalogs.metadata(&catalogs.catalog, "shadowed").is_some(),
            definite
        );
    }
}
