use super::super::super::{supplement_from_file, tests::fixture_root};
use super::super::migration_shape_projection;
use super::{recovered_definition, Snapshot};
use crate::test_support::FsSources;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn recovered_definition_respects_the_first_definite_source() {
    let migration = "view-output-conditional-binding.sql";
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-auxiliary-replay/view-output-conditional-binding.sql"
    )));
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let relation = state.relation("public", "unqualified_event_ids").unwrap();
    let view = relation.view.as_ref().unwrap();
    let snapshot: Snapshot = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/view-source-conditional-candidates.json"
    )))
    .unwrap();

    for (source, reachable) in [("audit", false), ("archive", true), ("public", true)] {
        let definition = &snapshot.views[source].definition;
        assert_eq!(
            recovered_definition(view, relation, definition, &snapshot).is_some(),
            reachable,
            "{source}"
        );
    }
}

#[test]
fn migration_shape_requires_observed_sources_to_match_unbound_migration_reads() {
    let root = fixture_root();
    let migration = "unbound-view-source.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let saved = supplement_from_file(
        &state,
        schema,
        &root,
        "unbound-view-source.json",
        &FsSources,
    )
    .unwrap();
    let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
    assert_eq!(
        observed.view_definition_gaps().collect::<Vec<_>>(),
        [
            crate::catalog::CatalogObjectRef::View("ambiguous_event_ids".into()),
            crate::catalog::CatalogObjectRef::View("dynamic_owner_event_ids".into()),
            crate::catalog::CatalogObjectRef::View("qualified_stale_event_ids".into()),
            crate::catalog::CatalogObjectRef::View("stale_cross_schema_join".into()),
            crate::catalog::CatalogObjectRef::View("stale_default_system_relation".into()),
            crate::catalog::CatalogObjectRef::View("stale_event_ids".into()),
            crate::catalog::CatalogObjectRef::View("stale_system_relation_rows".into()),
            crate::catalog::CatalogObjectRef::View("swapped_whole_row_read".into()),
        ]
    );
    for view in [
        "joined_event_ids",
        "cross_schema_event_ids",
        "cross_schema_event_rows",
        "application_relation_ids",
    ] {
        assert!(observed.try_view_query(view).is_ok(), "{view}");
    }
    for name in ["system_relation_ids", "system_relation_rows"] {
        let cache = observed.projections().view_projections.get().unwrap();
        let cached = cache.get(name).unwrap().cached_query().unwrap().clone();
        let query = observed.try_view_query(name).unwrap();
        assert!(std::sync::Arc::ptr_eq(&cached, &query), "{name}");
        let usage = no_mistakes_postgres_sql::usage::SqlCatalogUsage::collect(&[
            sqlparser::ast::Statement::Query(Box::new((*query).clone())),
        ]);
        assert_eq!(usage.relations, ["pg_catalog.pg_class".into()].into());
        if name == "system_relation_rows" {
            assert_eq!(
                usage.wildcard_relations,
                ["pg_catalog.pg_class".into()].into()
            );
        }
    }
    for view in ["event_ids", "qualified_event_ids"] {
        assert_eq!(
            observed.try_view_query(view).unwrap().to_string(),
            "SELECT id FROM public.events"
        );
    }
}

#[test]
fn renamed_sources_require_unambiguous_column_bindings() {
    let root = fixture_root();
    let migration = "guarded-rename-reads.sql";
    let sql = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let relation = state.relation("public", "summary").unwrap();
    let view = relation.view.as_ref().unwrap();
    let snapshot: Snapshot = serde_json::from_str(
        &std::fs::read_to_string(root.join("guarded-rename-reads.json")).unwrap(),
    )
    .unwrap();
    let recovered: Vec<_> = snapshot
        .views
        .iter()
        .filter(|(_, entry)| {
            recovered_definition(view, relation, &entry.definition, &snapshot).is_some()
        })
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(recovered, ["alias", "bare", "qualified"]);
}
