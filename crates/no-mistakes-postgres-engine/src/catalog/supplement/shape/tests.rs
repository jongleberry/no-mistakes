use super::super::{
    supplement_from_file, supplement_from_value, tests::fixture_root, CatalogTreatment,
};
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
    let replay = migration_shape_projection(&state, schema, None).unwrap();
    let gap = crate::catalog::CatalogObjectRef::View("event_intervals".into());
    assert_eq!(
        replay.view_definition_gaps().collect::<Vec<_>>(),
        std::slice::from_ref(&gap)
    );
    assert!(replay.recovered_view_reads("event_intervals").is_none());

    for (catalog, matches) in [
        ("named-argument-view-reads.json", true),
        ("named-argument-view-reads-stale.json", false),
    ] {
        let saved = supplement_from_file(&state, schema, &root, catalog, &FsSources).unwrap();
        let value =
            serde_json::from_str(&std::fs::read_to_string(root.join(catalog)).unwrap()).unwrap();
        let live = supplement_from_value(&state, schema, value).unwrap();
        for input in [&saved, &live] {
            let observed = migration_shape_projection(&state, schema, Some(input)).unwrap();
            let gaps = observed.view_definition_gaps().collect::<Vec<_>>();
            let reads = observed.recovered_view_reads("event_intervals");
            if matches {
                assert!(gaps.is_empty(), "{catalog}");
                assert_eq!(reads.unwrap().columns, ["duration".into()].into());
            } else {
                assert_eq!(gaps, std::slice::from_ref(&gap), "{catalog}");
                assert!(reads.is_none(), "{catalog}");
            }
        }
    }
}

#[test]
fn migration_shape_recovers_a_surviving_joined_wildcard_from_its_original_columns() {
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
    let sql = saved.project(CatalogTreatment::Sql).unwrap();
    let columns = sql
        .view_relation("joined_events")
        .unwrap()
        .columns
        .as_ref()
        .unwrap();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns["id"].data_type, "integer");
    assert_eq!(columns["payload"].data_type, "text");

    let observed = migration_shape_projection(&state, schema, Some(&saved)).unwrap();
    let view = observed.view_relation("joined_events").unwrap();
    assert!(!view.definition.is_empty());
    assert_eq!(observed.view_definition_gaps().count(), 0);
    assert_eq!(
        observed
            .recovered_view_reads("joined_events")
            .unwrap()
            .columns,
        ["id".into(), "payload".into(), "event_id".into()].into()
    );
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

#[test]
fn complete_inventory_keeps_replayed_comments_in_both_projections() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement")
        .join("schema-gap-policy/comment-overlay");
    let observed = std::fs::read_to_string(root.join("complete.json")).unwrap();
    let schema = Some("public");
    for file in ["inventory.sql", "types.sql"] {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
        let state = SchemaState::from_named_files(&[(file, &facts)]);
        let saved =
            supplement_from_file(&state, schema, &root, "complete.json", &FsSources).unwrap();
        let live = supplement_from_value(&state, schema, serde_json::from_str(&observed).unwrap())
            .unwrap();
        for input in [&saved, &live] {
            let shape = migration_shape_projection(&state, schema, Some(input)).unwrap();
            let sql = input.project(CatalogTreatment::Sql).unwrap();
            for projection in [&shape, &sql] {
                let columns = &projection.table("parcels").unwrap().columns;
                let comments: Vec<_> = columns.iter().map(|c| c.comment.as_deref()).collect();
                assert_eq!(
                    comments,
                    [
                        Some("new description"),
                        None,
                        Some("current description"),
                        Some("observed description"),
                        Some("catalog only")
                    ],
                    "{file}"
                );
            }
            let db = input.project(CatalogTreatment::Database).unwrap();
            let columns = &db.table("parcels").unwrap().columns;
            assert_eq!(columns[0].comment, None);
            assert_eq!(columns[1].comment.as_deref(), Some("obsolete"));
            let skipped = input.project(CatalogTreatment::Skip).unwrap();
            let columns = &skipped.table("parcels").unwrap().columns;
            assert_eq!(
                columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
                ["observed", "inherited"]
            );
        }
    }
}

#[test]
fn stale_filter_change_refuses_recovered_count_owner_evidence_despite_matching_reads() {
    let root = fixture_root();
    let migration = "count-owner-stale-filter.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let saved = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "count-owner-stale-filter.json",
        &FsSources,
    )
    .unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&saved)).unwrap();
    assert!(shape
        .recovered_view_reads("filtered_project_counts")
        .is_some());
    assert!(shape
        .recovered_view_reads("unfiltered_project_counts")
        .is_some());

    let analysis = shape.count_owners();
    let views: Vec<_> = analysis
        .findings
        .iter()
        .map(|finding| finding.view.as_str())
        .collect();
    assert_eq!(views, ["unfiltered_project_counts"]);
    assert_eq!(
        analysis.unanalyzable,
        [(
            crate::catalog::CatalogObjectRef::View("filtered_project_counts".into()),
            "recovered view definition differs in predicate or aggregate semantics".to_string(),
        )]
    );
}

#[test]
fn renamed_grouping_key_retains_recovered_count_owner_via_direct_reads() {
    let root = fixture_root();
    let migration = "count-owner-renamed-key.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let saved = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "count-owner-renamed-key.json",
        &FsSources,
    )
    .unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&saved)).unwrap();
    let analysis = shape.count_owners();
    let views: Vec<_> = analysis
        .findings
        .iter()
        .map(|finding| finding.view.as_str())
        .collect();
    assert_eq!(views, ["project_counts"]);
    assert!(analysis.unanalyzable.is_empty());
}

#[test]
fn grouped_count_owner_recognizes_ordinal_positions_and_pg_catalog_count() {
    let root = fixture_root();
    let migration = "count-owner-ordinal.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let saved = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "count-owner-ordinal.json",
        &FsSources,
    )
    .unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&saved)).unwrap();
    let analysis = shape.count_owners();
    let views: Vec<_> = analysis
        .findings
        .iter()
        .map(|finding| finding.view.as_str())
        .collect();
    assert_eq!(views, ["ordinal_project_counts"]);
    assert!(analysis.unanalyzable.is_empty());
}

#[test]
fn saved_ordinal_count_owner_view_is_reported_after_recovery() {
    let root = fixture_root();
    let migration = "count-owner-saved-ordinal.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let saved = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "count-owner-saved-ordinal.json",
        &FsSources,
    )
    .unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&saved)).unwrap();
    let analysis = shape.count_owners();
    let views: Vec<_> = analysis
        .findings
        .iter()
        .map(|finding| finding.view.as_str())
        .collect();
    assert_eq!(views, ["project_counts"]);
    assert!(analysis.unanalyzable.is_empty());
}
