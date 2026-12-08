use super::SchemaCatalog;
use std::collections::BTreeSet;
use std::sync::Arc;

fn catalog() -> SchemaCatalog {
    let path = crate::test_support::rule_fixture_root("postgres-bounded-statements")
        .join("view-projection-columns/schema.json");
    SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn view_output_names_are_independent_of_key_inference() {
    let catalog = catalog();
    for (view, expected) in [
        ("simple_view", vec!["active", "id", "label_text"]),
        ("grouped_view", vec!["active", "id"]),
        ("union_view", vec!["key"]),
        ("nested_view", vec!["id"]),
        ("cte_view", vec!["id"]),
        ("quoted_view", vec!["MiXeD"]),
    ] {
        let names = catalog.view_column_names(view).unwrap();
        let expected: BTreeSet<String> = expected.into_iter().map(str::to_owned).collect();
        assert_eq!(names.as_ref(), &expected, "{view}");
    }
}

#[test]
fn uncertain_view_output_names_and_colliding_identities_stay_unknown() {
    let catalog = catalog();
    for view in [
        "wildcard_view",
        "joined_wildcard_view",
        "unaliased_derived_view",
        "multiple_sources_wildcard_view",
        "qualified_wildcard_view",
        "unnamed_view",
        "values_view",
        "non_query_view",
        "invalid_view",
        "multiple_view",
        "by_name_view",
        "pipe_view",
        "colliding_view",
        "missing_view",
    ] {
        assert!(catalog.view_column_names(view).is_none(), "{view}");
    }
}

#[test]
fn derived_wildcards_preserve_order_and_partial_aliases() {
    let layout = catalog()
        .view_column_layout("nested_wildcard_view")
        .unwrap();
    assert_eq!(layout.as_ref(), ["PublicId", "display_name", "enabled"]);
}

#[test]
fn derived_alias_lists_name_computed_and_union_outputs() {
    let catalog = catalog();
    for (name, expected) in [
        (
            "computed_derived_view",
            vec!["NextId", "FullLabel", "enabled"],
        ),
        ("union_derived_view", vec!["entry_id", "label"]),
    ] {
        assert!(catalog.try_view_query(name).is_ok(), "{name}");
        assert_eq!(
            catalog.view_column_layout(name).as_deref().unwrap(),
            expected
        );
    }
}

#[test]
fn view_projection_preparation_is_lazy_shared_and_catalog_local() {
    let catalog = catalog();
    assert!(catalog.projections.get().is_none());
    assert!(catalog.view_query("missing_view").is_none());
    assert!(catalog.projections.get().is_none());
    let names = catalog.view_column_names("simple_view").unwrap();
    let query = catalog.view_query("simple_view").unwrap();
    assert_eq!(
        catalog.projections().view_projections.get().unwrap().len(),
        1
    );
    for _ in 0..10 {
        assert!(Arc::ptr_eq(
            &names,
            &catalog.view_column_names("simple_view").unwrap()
        ));
        assert!(Arc::ptr_eq(
            &query,
            &catalog.view_query("public.simple_view").unwrap()
        ));
    }
    let cloned = catalog.clone();
    assert!(Arc::ptr_eq(
        &query,
        &cloned.view_query("simple_view").unwrap()
    ));
    let independent = self::catalog();
    assert!(!Arc::ptr_eq(
        &query,
        &independent.view_query("simple_view").unwrap()
    ));
    for _ in 0..2 {
        assert!(catalog.view_query("invalid_view").is_none());
    }
    assert_eq!(
        catalog.projections().view_projections.get().unwrap().len(),
        2
    );
}

#[test]
fn concurrent_view_queries_reuse_one_prepared_ast() {
    let catalog = catalog();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| catalog.view_query("simple_view").unwrap()))
            .collect();
        let queries: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(queries.iter().all(|query| Arc::ptr_eq(&queries[0], query)));
    });
    assert_eq!(
        catalog.projections().view_projections.get().unwrap().len(),
        1
    );
}

#[test]
fn catalog_column_names_cover_wildcards_and_keep_output_order() {
    let path = crate::test_support::rule_fixture_root("postgres-explicit-columns")
        .join("catalog-view-writes/schema.json");
    let catalog = SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    let expected: BTreeSet<String> = ["id", "quantity", "doubled"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let names = catalog.view_column_names("public.visible_items").unwrap();
    assert_eq!(names.as_ref(), &expected);
    assert_eq!(
        catalog
            .view_column_layout("visible_items")
            .unwrap()
            .as_ref(),
        ["id", "quantity", "doubled"]
    );
    assert!(catalog.view_query("visible_items").is_some());

    let class = catalog.builtin_relation("pg_catalog.pg_class").unwrap();
    assert_eq!(class.name, "pg_catalog.pg_class");
    assert!(class.columns.contains(&"oid"));
    let inherits = catalog.builtin_relation("pg_inherits").unwrap();
    assert_eq!(
        inherits.columns,
        ["inhrelid", "inhparent", "inhseqno", "inhdetachpending"]
    );
    assert!(catalog.builtin_relation("other.pg_class").is_none());
}

#[test]
fn invalid_view_ordinals_keep_names_without_proving_layout() {
    let catalog = catalog();
    for (view, columns) in [
        ("duplicate_ordinal_view", &["id", "label"][..]),
        ("missing_ordinal_view", &["id"][..]),
        ("gapped_ordinal_view", &["id", "label"][..]),
    ] {
        let names = catalog.view_column_names(view).unwrap();
        assert_eq!(
            names.as_ref(),
            &columns
                .iter()
                .map(|column| (*column).to_owned())
                .collect::<BTreeSet<_>>(),
            "{view}",
        );
        assert!(catalog.view_column_layout(view).is_none(), "{view}");
    }
}

#[test]
fn schemaless_catalog_prefers_builtin_pg_catalog_over_legacy_bare_table() {
    let catalog = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"pg_class":{"columns":{"id":{"dataType":"integer","ordinalPosition":1}}}}}"#,
    )
    .unwrap();
    assert!(catalog.relation("pg_catalog.pg_class").is_none());
    assert!(catalog.bounded_relation("pg_catalog.pg_class").is_none());
    assert_eq!(
        catalog
            .builtin_relation("pg_catalog.pg_class")
            .unwrap()
            .name,
        "pg_catalog.pg_class"
    );
    assert!(catalog.relation("pg_class").is_some());
    assert!(catalog
        .builtin_relation("\"pg_catalog.pg_class\"")
        .is_none());
}
