use super::super::table::Comparison;
use super::super::{
    static_projection, supplement_from_file, tests::fixture_root, CatalogTreatment,
};
use crate::catalog::snapshot::{SnapshotPartition, SnapshotTable};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};

#[test]
fn direct_merge_preserves_proven_default_only_and_records_conflict() {
    let facts =
        extract_migration_facts("CREATE TABLE events (id integer) PARTITION BY RANGE (id);");
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let relation = state.relations.values().next().unwrap();
    let mut baseline = SnapshotTable {
        physical_partition: Some(SnapshotPartition {
            key: "RANGE (id)".into(),
            default_only: Some(false),
            ..Default::default()
        }),
        ..Default::default()
    };
    let candidate = SnapshotTable {
        physical_partition: Some(SnapshotPartition {
            key: "RANGE (id)".into(),
            default_only: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut conflicts = Vec::new();
    let mut context = Comparison::new("public.events".into(), &mut conflicts);
    super::merge(relation, &mut baseline, &candidate, &mut context);
    assert_eq!(
        baseline.physical_partition.as_ref().unwrap().default_only,
        Some(false)
    );
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].field, "defaultOnly");
}

#[test]
fn proven_default_only_reports_conflict_and_preserves_sql_value() {
    let root = fixture_root();
    let name = "default-only-drift.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "default-only-drift.json", &FsSources).unwrap();
    let conflict = result
        .conflicts
        .iter()
        .find(|c| c.object == "table:public.events" && c.field == "defaultOnly")
        .expect("expected defaultOnly conflict");
    assert_eq!(conflict.relation, "public.events");
    assert_eq!(conflict.category, Some(SchemaCoverageCategory::Partitions));
    assert_eq!(conflict.migration_value, serde_json::json!(false));
    assert_eq!(conflict.catalog_value, serde_json::json!(true));
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap()
            .default_only,
        Some(false)
    );
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap()
            .default_only,
        Some(true)
    );
    assert!(result
        .project(CatalogTreatment::Skip)
        .unwrap()
        .table("events")
        .is_none());
}

#[test]
fn proven_default_only_survives_catalog_without_default_only_field() {
    let root = fixture_root();
    let name = "default-only-drift.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "default-only-omitted.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap()
            .default_only,
        Some(false)
    );
}

#[test]
fn legacy_default_only_for_a_hidden_branch_does_not_report_drift() {
    let root = fixture_root();
    let name = "default-only-hidden-branch.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    for (snapshot, has_conflict) in [
        ("default-only-hidden-branch.json", false),
        ("default-only-hidden-branch-leaf-aware.json", true),
    ] {
        let result = supplement_from_file(&state, None, &root, snapshot, &FsSources).unwrap();
        let fields: Vec<_> = result
            .conflicts
            .iter()
            .map(|conflict| conflict.field)
            .collect();
        assert_eq!(
            fields,
            if has_conflict {
                &["defaultLeafOnly"][..]
            } else {
                &[]
            },
            "{snapshot}"
        );
        for (treatment, default_only) in [
            (CatalogTreatment::Sql, false),
            (CatalogTreatment::Database, has_conflict),
        ] {
            let catalog = result.project(treatment).unwrap();
            let key = catalog
                .table("public.events")
                .unwrap()
                .partition_key
                .as_ref()
                .unwrap();
            assert_eq!(key.default_leaf_only, Some(default_only), "{snapshot}");
            assert_eq!(key.default_only, Some(true), "{snapshot}");
        }
    }
}

#[test]
fn foreign_partition_preserves_the_parents_key_and_detects_stale_catalog_keys() {
    let root = fixture_root().join("foreign-partition");
    let name = "schema.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    let key = catalog
        .table("events")
        .unwrap()
        .partition_key
        .as_ref()
        .unwrap();
    assert_eq!(key.default_only, Some(false));
    assert_eq!(key.default_leaf_only, Some(false));
    assert!(catalog.table("events_archive").is_none());
    let shape = super::super::migration_shape_projection(&state, Some("public"), None).unwrap();
    assert_eq!(
        shape
            .migration_object_location("table:events")
            .unwrap()
            .file,
        name
    );
    assert!(shape
        .migration_object_location("table:events_archive")
        .is_none());
    let key = catalog
        .table("live_events")
        .unwrap()
        .partition_key
        .as_ref()
        .unwrap();
    assert_eq!(key.default_leaf_only, Some(true));
    assert!(state.relations[&("public".into(), "live_events".into())]
        .coverage
        .indexes
        .is_proven());
    assert!(
        !state.relations[&("public".into(), "explicit_events".into())]
            .coverage
            .indexes
            .is_proven()
    );
    for table in ["local_archive", "local_live_archive"] {
        assert!(catalog.table(table).unwrap().indexes.is_empty(), "{table}");
    }

    let result =
        supplement_from_file(&state, Some("public"), &root, "stale-key.json", &FsSources).unwrap();
    let [conflict] = result.conflicts.as_slice() else {
        panic!("expected one stale partition key: {:?}", result.conflicts);
    };
    assert_eq!(conflict.field, "partitionKey");
    assert_eq!(conflict.migration_value, serde_json::json!("RANGE(id)"));
    assert_eq!(
        conflict.catalog_value,
        serde_json::json!("RANGE (bucket_id)")
    );
}

#[test]
fn legacy_default_branch_with_a_partition_key_is_ineligible_for_the_exemption() {
    let result = supplement_from_file(
        &SchemaState::default(),
        None,
        &fixture_root(),
        "default-only-retained-branch.json",
        &FsSources,
    )
    .unwrap();
    let catalog = result.project(CatalogTreatment::Database).unwrap();
    let key = catalog
        .table("events")
        .unwrap()
        .partition_key
        .as_ref()
        .unwrap();
    assert_eq!(key.default_only, Some(true));
    assert_eq!(key.default_leaf_only, Some(false));
}

#[test]
fn legacy_default_untyped_leaf_preserves_uncertainty_until_replay_proves_it() {
    let root = fixture_root();
    let name = "default-only-untyped-leaf.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    for (state, expected) in [
        (SchemaState::default(), None),
        (SchemaState::from_named_files(&[(name, &facts)]), Some(true)),
    ] {
        let result = supplement_from_file(
            &state,
            Some("public"),
            &root,
            "default-only-untyped-leaf.json",
            &FsSources,
        )
        .unwrap();
        assert!(!result
            .conflicts
            .iter()
            .any(|conflict| conflict.field == "defaultLeafOnly"));
        let catalog = result.project(CatalogTreatment::Sql).unwrap();
        let key = catalog
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap();
        assert_eq!(key.default_leaf_only, expected);
    }
}

#[test]
fn foreign_partition_survives_a_cascade_on_its_reused_servers_old_wrapper() {
    let root = fixture_root().join("foreign-partition");
    let name = "server-reuse.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    for (table, partition) in [("events", "events_archive"), ("audit", "audit_archive")] {
        assert!(state.relation("public", partition).is_some(), "{partition}");
        let key = catalog
            .table(table)
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap();
        assert_eq!(key.default_leaf_only, Some(false), "{table}");
    }
}

#[test]
fn foreign_partition_replay_tracks_do_renames_cascades_and_uncertainty() {
    let root = fixture_root().join("foreign-partition");
    let name = "do-server-changes.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let archive = state.relation("public", "events_archive").unwrap();
    assert!(
        archive.coverage.partitions.is_proven(),
        "{:?}",
        archive.coverage.partitions
    );
    for table in ["retired_remote", "retired_other"] {
        assert!(state
            .dropped_tables
            .contains_key(&("public".into(), table.into())));
    }
    for table in ["uncertain_remote", "uncertain_alias_remote"] {
        let uncertain = state.relation("public", table).unwrap();
        assert!(!uncertain.coverage.partitions.is_proven(), "{table}");
    }
}

#[test]
fn foreign_partition_covered_by_a_do_exception_handler_cannot_grant_the_exemption() {
    assert_foreign_partition_control(
        "do-server-rollback.sql",
        &[("events", None), ("retired", Some(true))],
    );
}

#[test]
fn foreign_partition_replay_honors_direct_drops_decoded_bodies_loops_and_wrapper_renames() {
    assert_foreign_partition_control(
        "do-foreign-control.sql",
        &[
            ("direct", None),
            ("escaped", None),
            ("escaped_direct", Some(true)),
            ("escaped_skip", Some(false)),
            ("looped", None),
            ("renamed", Some(true)),
            ("wrapper_case", None),
        ],
    );
}

fn assert_foreign_partition_control(name: &str, expectations: &[(&str, Option<bool>)]) {
    let sql = std::fs::read_to_string(fixture_root().join("foreign-partition").join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    for &(table, expected) in expectations {
        let key = catalog
            .table(table)
            .and_then(|table| table.partition_key.as_ref())
            .unwrap_or_else(|| panic!("missing key for {table}: {:?}", state.opaque_statements));
        assert_eq!(key.default_leaf_only, expected, "{table}");
        assert_eq!(
            state
                .relation("public", &format!("{table}_archive"))
                .is_some(),
            expected != Some(true),
            "{table}"
        );
    }
}

#[test]
fn foreign_partition_survives_labeled_exit_and_replay_resumes_after_its_target() {
    let root = fixture_root().join("foreign-partition");
    let name = "do-server-exits.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let events = state.relation("public", "events_archive").unwrap();
    assert!(events.coverage.partitions.is_proven());
    assert!(state
        .dropped_tables
        .contains_key(&("public".into(), "retired_archive".into())));
    let uncertain = state.relation("public", "uncertain_archive").unwrap();
    assert!(!uncertain.coverage.partitions.is_proven());
    let cleanup = state.relation("public", "cleanup_archive").unwrap();
    assert!(!cleanup.coverage.partitions.is_proven());
    let guarded = state.relation("public", "guarded_archive").unwrap();
    assert!(!guarded.coverage.partitions.is_proven());
    let catalog = static_projection(&state, Some("public")).unwrap();
    let key = catalog
        .table("events")
        .unwrap()
        .partition_key
        .as_ref()
        .unwrap();
    assert_eq!(key.default_leaf_only, Some(false));
}

#[test]
fn foreign_partition_on_a_definitely_recreated_server_is_removed_by_cascade() {
    let root = fixture_root().join("foreign-partition");
    let name = "do-server-recreated-cascade.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert!(state
        .dropped_tables
        .contains_key(&("public".into(), "events_archive".into())));
    let catalog = static_projection(&state, Some("public")).unwrap();
    let key = catalog
        .table("events")
        .unwrap()
        .partition_key
        .as_ref()
        .unwrap();
    assert_eq!(key.default_leaf_only, Some(true));
}

#[test]
fn valid_only_indexes_are_reused_after_foreign_partitions_are_added() {
    let root = fixture_root().join("foreign-partition");
    let name = "index-reuse.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    for table in ["early_events", "validated_events"] {
        let relation = &state.relations[&("public".into(), table.into())];
        assert_eq!(
            relation.indexes.len(),
            1,
            "{table}: {:?}",
            relation.indexes.keys()
        );
        let (_, index) = relation.indexes.first_key_value().unwrap();
        assert_eq!(index.name, format!("{table}_id_idx"));
        assert_eq!(
            index.partition_of.as_ref().unwrap().2,
            "parent_events_id_idx"
        );
        assert!(relation.coverage.indexes.is_proven(), "{table}");
    }
}

#[test]
fn unsupported_atomic_routine_does_not_execute_its_server_drop() {
    let root = fixture_root().join("foreign-partition");
    let name = "unsupported-atomic-routine.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert!(state
        .relations
        .contains_key(&("public".into(), "events_archive".into())));
    assert!(!state
        .relations
        .contains_key(&("public".into(), "retired_events_archive".into())));
}

#[test]
fn routine_case_alias_does_not_hide_a_top_level_server_drop() {
    let root = fixture_root().join("foreign-partition");
    let name = "routine-case-alias.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert!(state
        .dropped_tables
        .contains_key(&("public".into(), "events_archive".into())));
}

#[test]
fn unproven_default_only_accepts_catalog_value_without_conflict() {
    let root = fixture_root();
    let name = "default-only-unproven.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert_eq!(
        static_projection(&state, Some("public"))
            .unwrap()
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap()
            .default_only,
        None
    );
    let result =
        supplement_from_file(&state, None, &root, "default-only-drift.json", &FsSources).unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|c| c.relation == "public.events" && c.field == "defaultOnly"),
        "{:?}",
        result.conflicts
    );
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .table("events")
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap()
            .default_only,
        Some(true)
    );
}
