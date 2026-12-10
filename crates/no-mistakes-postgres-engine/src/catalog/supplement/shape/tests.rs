use super::super::{supplement_from_file, supplement_from_value, tests::fixture_root};
use super::migration_shape_projection;
use crate::test_support::FsSources;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn migration_shape_restores_unproven_view_definitions_from_catalog_evidence() {
    let root = fixture_root();
    let migration = "view-enum-types.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let catalog = "view-enum-types.json";
    let observed = std::fs::read_to_string(root.join(catalog)).unwrap();
    let live =
        supplement_from_value(&state, schema, serde_json::from_str(&observed).unwrap()).unwrap();
    let saved = supplement_from_file(&state, schema, &root, catalog, &FsSources).unwrap();
    let live = migration_shape_projection(&state, schema, Some(&live)).unwrap();
    let saved = migration_shape_projection(&state, schema, Some(&saved)).unwrap();

    for projection in [&saved, &live] {
        assert_eq!(
            projection
                .try_view_query("grouped_widgets")
                .unwrap()
                .to_string(),
            "SELECT id AS widget_id FROM public.widgets GROUP BY id"
        );
    }
    let proven = saved.view_relation("widget_states").unwrap();
    assert!(!proven.definition.is_empty());
    assert_eq!(
        live.view_relation("widget_states").unwrap().definition,
        proven.definition
    );
}

#[test]
fn migration_shape_keeps_uncertain_views_until_catalog_evidence_excludes_them() {
    let root = fixture_root();
    let migration = "uncatalogued-cascaded-view.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let replay = migration_shape_projection(&state, schema, None).unwrap();
    assert!(replay.view_relation("legacy_ids").is_none());
    assert_eq!(
        replay.view_definition_gaps().collect::<Vec<_>>(),
        [crate::catalog::CatalogObjectRef::View("legacy_ids".into())]
    );

    let saved = supplement_from_file(
        &state,
        schema,
        &root,
        "uncatalogued-cascaded-view.json",
        &FsSources,
    )
    .unwrap();
    let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
    assert!(observed.view_relation("legacy_ids").is_none());
    assert_eq!(observed.view_definition_gaps().count(), 0);
}

#[test]
fn migration_shape_restores_observed_view_reads_after_a_source_column_rename() {
    let root = fixture_root();
    let migration = "renamed-view-source.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let saved = supplement_from_file(
        &state,
        schema,
        &root,
        "renamed-view-source.json",
        &FsSources,
    )
    .unwrap();
    let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
    assert_eq!(observed.view_definition_gaps().count(), 0);
    assert_eq!(
        observed.try_view_query("event_ids").unwrap().to_string(),
        "SELECT event_id AS id FROM events"
    );
}

#[test]
fn migration_shape_distinguishes_argument_labels_from_column_reads() {
    let root = fixture_root();
    let migration = "named-argument-view-reads.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    for (catalog, expected_gaps) in [
        ("named-argument-view-reads.json", vec![]),
        (
            "named-argument-view-reads-stale.json",
            vec![crate::catalog::CatalogObjectRef::View(
                "event_intervals".into(),
            )],
        ),
    ] {
        let saved = supplement_from_file(&state, schema, &root, catalog, &FsSources).unwrap();
        let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
        assert_eq!(
            observed.view_definition_gaps().collect::<Vec<_>>(),
            expected_gaps,
            "{catalog}"
        );
    }
}

#[test]
fn migration_shape_keeps_the_read_gap_when_a_catalog_only_confirms_view_presence() {
    let root = fixture_root();
    let migration = "joined-view-after-cascade.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let replay = migration_shape_projection(&state, schema, None).unwrap();
    assert!(replay.view_relation("joined_events").is_none());

    let saved = supplement_from_file(
        &state,
        schema,
        &root,
        "joined-view-after-cascade.json",
        &FsSources,
    )
    .unwrap();
    let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
    let view = observed.view_relation("joined_events").unwrap();
    assert!(view.definition.is_empty());
    assert_eq!(
        observed.view_definition_gaps().collect::<Vec<_>>(),
        [crate::catalog::CatalogObjectRef::View(
            "joined_events".into()
        )]
    );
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
fn migration_shape_keeps_a_view_binding_after_a_nearer_table_is_created() {
    let root = fixture_root();
    let migration = "view-source-later-shadow.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    for catalog in [
        "view-source-before-shadow.json",
        "view-source-after-shadow.json",
    ] {
        let saved = supplement_from_file(&state, schema, &root, catalog, &FsSources).unwrap();
        let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
        assert_eq!(observed.view_definition_gaps().count(), 0, "{catalog}");
        assert!(
            observed.try_view_query("original_event_ids").is_ok(),
            "{catalog}"
        );
    }
}
