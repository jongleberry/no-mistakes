use super::{PartitionFacts, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn caught_table_ddl_keeps_both_partition_memberships_possible() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/do-table-rollback.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("do-table-rollback.sql", &facts)]);
    let partitions = PartitionFacts::from_state(&state);
    for (table, child) in [
        ("dropped_events", "dropped_events_archive"),
        ("detached_events", "detached_events_archive"),
        ("created_events", "created_events_child"),
        ("attached_events", "attached_events_default"),
    ] {
        let child = state.relation("public", child).unwrap();
        assert!(child.coverage.partitions.allows_only_removal(), "{table}");
        let parent = state.relation("public", table).unwrap();
        assert_eq!(partitions.default_only(parent), (None, None), "{table}");
    }
}

#[test]
fn definite_server_cleanup_removes_partitions_after_a_possible_drop() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/server-cleanup.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("server-cleanup.sql", &facts)]);
    assert!(state.relation("public", "events_archive").is_none());
    assert!(state.relation("public", "archived_events").is_none());
    assert!(state.relation("public", "renamed_archive").is_some());
    let partitions = PartitionFacts::from_state(&state);
    for (table, expected) in [("events", Some(true)), ("renamed_events", None)] {
        let parent = state.relation("public", table).unwrap();
        assert_eq!(
            partitions.default_only(parent),
            (expected, expected),
            "{table}"
        );
    }
}

fn wrapper_migrations() -> [no_mistakes_postgres_sql::SqlSchemaFileFacts; 3] {
    let setup = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/server-recreated-wrapper.sql"
    ));
    let old = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/drop-old-wrapper.sql"
    ));
    let new = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/drop-new-wrapper.sql"
    ));
    [setup, old, new].map(extract_migration_facts)
}

#[test]
fn wrapper_cleanup_withholds_the_exemption_until_the_last_possible_binding_is_gone() {
    let [setup, old, new] = wrapper_migrations();
    for (first, last) in [(&old, &new), (&new, &old)] {
        let partial = SchemaState::from_named_files(&[("01.sql", &setup), ("02.sql", first)]);
        let child = partial.relation("public", "events_archive").unwrap();
        assert!(child.coverage.partitions.allows_only_removal());
        let parent = partial.relation("public", "events").unwrap();
        assert_eq!(
            PartitionFacts::from_state(&partial).default_only(parent),
            (None, None)
        );

        let cleaned = SchemaState::from_named_files(&[
            ("01.sql", &setup),
            ("02.sql", first),
            ("03.sql", last),
        ]);
        assert!(cleaned.relation("public", "events_archive").is_none());
        let parent = cleaned.relation("public", "events").unwrap();
        assert_eq!(
            PartitionFacts::from_state(&cleaned).default_only(parent),
            (Some(true), Some(true))
        );
    }
}

#[test]
fn possible_table_cascade_can_free_an_inherited_table_name_for_a_partition() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/cascade-replacement.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("cascade-replacement.sql", &facts)]);
    let archive = state.relation("public", "archive").unwrap();
    assert!(archive
        .possible_replacement_parents()
        .any(|parent| parent == &("public".into(), "events".into())));
    let parent = state.relation("public", "events").unwrap();
    assert_eq!(
        PartitionFacts::from_state(&state).default_only(parent),
        (None, None)
    );
}

#[test]
fn possible_detach_preserves_an_existing_table_name() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/detach-retains-name.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("detach-retains-name.sql", &facts)]);
    let archive = state.relation("public", "archive").unwrap();
    assert!(
        archive.coverage.partitions.allows_only_removal(),
        "{:?}, {:?}",
        archive.coverage.partitions,
        state.opaque_statements
    );
    assert!(archive.possible_replacement_parents().next().is_none());
    let partitions = PartitionFacts::from_state(&state);
    let old_parent = state.relation("public", "old_events").unwrap();
    assert_eq!(partitions.default_only(old_parent), (None, None));
    let parent = state.relation("public", "events").unwrap();
    assert_eq!(partitions.default_only(parent), (Some(true), Some(true)));
}

#[test]
fn wrapper_cleanup_preserves_a_possible_local_replacement() {
    let [setup, old, new] = wrapper_migrations();
    let replace = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-dropped-foreign-partition.sql"
    )));
    let view = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/dependent-replacement-view.sql"
    )));
    let drop_local = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/drop-local-replacement.sql"
    )));
    for (first, last) in [(&old, &new), (&new, &old)] {
        let mut files = vec![
            ("01.sql", &setup),
            ("02.sql", first),
            ("03.sql", &replace),
            ("04.sql", &view),
            ("05.sql", last),
        ];
        let replayed = SchemaState::from_named_files(&files);
        let parent = replayed.relation("public", "events").unwrap();
        assert_eq!(
            PartitionFacts::from_state(&replayed).default_only(parent),
            (None, None)
        );
        assert!(!replayed
            .dropped_tables
            .contains_key(&("public".into(), "events_archive".into())));

        let report = replayed
            .relation("public", "archive_report")
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!report.has_proven_definition());

        files.push(("06.sql", &drop_local));
        let cleaned = SchemaState::from_named_files(&files);
        let parent = cleaned.relation("public", "events").unwrap();
        assert_eq!(
            PartitionFacts::from_state(&cleaned).default_only(parent),
            (Some(true), Some(true))
        );
    }
}

#[test]
fn dropping_a_replacement_parent_releases_the_partition_name() {
    let [setup, old, new] = wrapper_migrations();
    let replace = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-dropped-foreign-partition.sql"
    )));
    let recreate = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-and-drop-parent.sql"
    )));
    let state = SchemaState::from_named_files(&[
        ("01.sql", &setup),
        ("02.sql", &old),
        ("03.sql", &replace),
        ("04.sql", &new),
        ("05.sql", &recreate),
    ]);
    let archive = state.relation("public", "events_archive").unwrap();
    assert_eq!(archive.partition_key.as_deref(), Some("RANGE(id)"));
    assert_eq!(
        PartitionFacts::from_state(&state).default_only(archive),
        (Some(false), Some(false))
    );
}

#[test]
fn server_cascades_remove_only_replacements_bound_to_the_dropped_servers() {
    let [setup, _, _] = wrapper_migrations();
    let same = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-foreign-on-same-server.sql"
    )));
    let other = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-foreign-on-other-server.sql"
    )));
    let drop_other = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/drop-replacement-server.sql"
    )));
    let same_cascade = SchemaState::from_named_files(&[("01.sql", &setup), ("02.sql", &same)]);
    let other_partial = SchemaState::from_named_files(&[("01.sql", &setup), ("02.sql", &other)]);
    let other_cascade = SchemaState::from_named_files(&[
        ("01.sql", &setup),
        ("02.sql", &other),
        ("03.sql", &drop_other),
    ]);
    for (state, expected) in [
        (same_cascade, Some(true)),
        (other_partial, None),
        (other_cascade, Some(true)),
    ] {
        let parent = state.relation("public", "events").unwrap();
        assert_eq!(
            PartitionFacts::from_state(&state).default_only(parent),
            (expected, expected)
        );
        assert_eq!(
            state.relation("public", "events_archive").is_none(),
            expected.is_some()
        );
    }
}

#[test]
fn detached_replacements_survive_a_former_parent_drop() {
    let [setup, old, new] = wrapper_migrations();
    let replace = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-dropped-foreign-partition.sql"
    )));
    let definite = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/detach-replacement-and-drop-parent.sql"
    ));
    let conditional = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/conditionally-detach-replacement-and-drop-parent.sql"
    ));
    for sql in [definite, conditional] {
        let detach = extract_migration_facts(sql);
        let state = SchemaState::from_named_files(&[
            ("01.sql", &setup),
            ("02.sql", &old),
            ("03.sql", &replace),
            ("04.sql", &new),
            ("05.sql", &replace),
            ("06.sql", &detach),
        ]);
        let archive = state.relation("public", "events_archive").unwrap();
        assert!(archive.possible_replacement_parents().next().is_none());
        assert!(!state
            .dropped_tables
            .contains_key(&("public".into(), "events_archive".into())));
    }
}

#[test]
fn surviving_replacement_withholds_proof_for_dependencies_on_the_original() {
    let [setup, old, new] = wrapper_migrations();
    let replace = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-dropped-foreign-partition.sql"
    )));
    let dependencies = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replacement-expression-dependencies.sql"
    )));
    let state = SchemaState::from_named_files(&[
        ("01.sql", &setup),
        ("02.sql", &old),
        ("03.sql", &replace),
        ("04.sql", &dependencies),
        ("05.sql", &new),
    ]);
    let settings = state.relation("public", "archive_settings").unwrap();
    assert!(!settings.coverage.columns.is_proven());
    assert!(!settings.coverage.triggers.is_proven());
    let observed = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replacement-expression-catalog.json"
    ))).unwrap();
    let supplement =
        crate::catalog::supplement::supplement_from_value(&state, Some("public"), observed)
            .unwrap();
    assert!(supplement
        .conflicts
        .iter()
        .all(|item| item.relation != "public.archive_settings"));
}

#[test]
fn complete_catalog_resolves_a_conditionally_detached_replacement_and_its_dependents() {
    use crate::catalog::supplement::{supplement_from_value, CatalogTreatment};

    let [setup, old, new] = wrapper_migrations();
    let replace = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replace-dropped-foreign-partition.sql"
    )));
    let dependencies = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/replacement-expression-dependencies.sql"
    )));
    let cascade = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/conditionally-detach-replacement-cascade.sql"
    )));
    let recreate = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/recreate-after-conditional-detach.sql"
    )));
    let mut files = vec![
        ("01.sql", &setup),
        ("02.sql", &old),
        ("03.sql", &replace),
        ("04.sql", &new),
        ("05.sql", &replace),
        ("06.sql", &dependencies),
        ("07.sql", &cascade),
    ];
    let optional = SchemaState::from_named_files(&files);
    files.push(("08.sql", &recreate));
    let required = SchemaState::from_named_files(&files);
    for (catalog, detached) in [
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres/schema-supplement/foreign-partition/conditionally-detach-replacement-absent.json"
        )), false),
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres/schema-supplement/foreign-partition/conditionally-detach-replacement-present.json"
        )), true),
    ] {
        let observed: serde_json::Value = serde_json::from_str(catalog).unwrap();
        let supplement = supplement_from_value(&optional, Some("public"), observed.clone()).unwrap();
        assert!(supplement.conflicts.is_empty(), "{:?}", supplement.conflicts);
        let projection = supplement.project(CatalogTreatment::Sql).unwrap();
        assert_eq!(projection.table("events_archive").is_some(), detached);
        let shape = crate::catalog::supplement::migration_shape_projection(
            &optional, Some("public"), Some(&supplement),
        ).unwrap();
        assert_eq!(shape.table("events_archive").is_some(), detached);


        let supplement = supplement_from_value(&required, Some("public"), observed).unwrap();
        if detached {
            assert!(supplement.conflicts.is_empty(), "{:?}", supplement.conflicts);
        } else {
            assert_eq!(supplement.conflicts.len(), 1, "{:?}", supplement.conflicts);
            assert_eq!(supplement.conflicts[0].relation, "public.events_archive");
            assert_eq!(supplement.conflicts[0].field, "relationKind");
        }
    }
}

#[test]
fn do_transaction_boundaries_withhold_sole_default_exemption() {
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/do_transaction_boundaries.sql"
    )));
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let partitions = PartitionFacts::from_state(&state);
    for parent_name in [
        "loop_parent",
        "loop_cond_parent",
        "drop_before_commit_parent",
        "cond_rb_chunk_parent",
        "cond_rb_inline_parent",
    ] {
        let parent = state.relation("public", parent_name).unwrap();
        assert_eq!(
            partitions.default_only(parent),
            (None, None),
            "{parent_name}"
        );
    }
}

#[test]
fn possibly_rolled_back_cascade_drop_omits_referencing_fk_from_snapshot() {
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/do_txn_possible_cascade_drop_fk.sql"
    )));
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let snapshot = super::super::snapshot_from_state(&state, Some("public"));
    assert!(
        snapshot.tables["c"].foreign_keys.is_empty(),
        "conditional DROP TABLE CASCADE must withhold referencing FK from proven catalog snapshot"
    );
    let pk_cols = |table: &str| {
        snapshot.tables[table]
            .primary_key
            .as_ref()
            .map(|pk| pk.columns.clone())
    };
    let has_col = |table: &str, col: &str| {
        snapshot.tables[table]
            .columns
            .as_ref()
            .is_some_and(|cols| cols.contains_key(col))
    };
    assert_eq!(pk_cols("c"), Some(vec!["id".to_string()]));
    assert_eq!(pk_cols("c_dom_pk"), Some(vec!["id".to_string()]));
    assert!(snapshot.tables["c_dom_pk"].foreign_keys.is_empty());
    assert!(snapshot.tables["c_row_dom_pk"].primary_key.is_none());
    assert!(snapshot.tables["c_row_dom_pk"].foreign_keys.is_empty());
    assert!(snapshot.tables["c_row_pk"].primary_key.is_none());
    assert!(snapshot.tables["c_row_pk"].foreign_keys.is_empty());
    assert_eq!(pk_cols("events_builtin_date"), Some(vec!["id".to_string()]));
    assert!(snapshot.tables["events_builtin_date"]
        .foreign_keys
        .is_empty());
    assert!(has_col("events_builtin_date", "happened_on"));
    assert_eq!(pk_cols("events_plain_date"), Some(vec!["id".to_string()]));
    assert!(has_col("events_plain_date", "happened_on"));
    assert!(snapshot.tables["events_row_date"].primary_key.is_none());
    assert!(snapshot.tables["events_row_date"]
        .columns
        .as_ref()
        .is_none_or(|c| c.is_empty()));
    assert!(!snapshot.tables["c_restrict"].foreign_keys.is_empty());
}
