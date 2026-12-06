use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Category, SchemaState};

fn replay(file: &str) -> SchemaState {
    let files = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(file, &files[0].1)])
}

#[test]
fn dependency_uncertainty_preserves_unrelated_indexes() {
    let state = replay("coverage_dependencies.sql");
    let owner = state.relation("public", "owner_table").unwrap();
    assert!(owner.check_constraints["owner_counter_positive"].validated);
    for category in [Category::Columns, Category::Constraints, Category::Indexes] {
        assert!(!state
            .coverage("public", "owner_table", category)
            .unwrap()
            .is_proven());
    }
    assert!(!state
        .coverage("public", "key_child", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "key_parent", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "index_control", Category::Indexes)
        .unwrap()
        .is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|item| item.reason.contains("unnamed expression index")));
    assert!(state
        .sequences
        .contains_key(&("public".into(), "owner_table_seq_id_seq".into())));
    assert_eq!(state.sequences.len(), 1);
}

#[test]
fn mutations_survive_discard_and_unknown_table_cascade() {
    let state = replay("coverage_replay_defaults.sql");
    let accounts = state.relation("public", "accounts").unwrap();
    assert_eq!(accounts.columns.len(), 2);
    assert!(accounts.columns[0].identity.is_some());
    assert!(!accounts.columns[1].nullable);
    assert_eq!(accounts.columns[1].data_type, "text");
    assert_eq!(
        accounts.columns[1].default_expression.as_deref(),
        Some("'ready'")
    );
    assert!(state.relation("pg_temp", "temp_before_discard").is_none());
    assert!(state.relation("public", "after_discard").is_some());
    assert_eq!(
        state.relation("public", "part_child").unwrap().partition_of,
        Some(("public".into(), "part_parent".into()))
    );
    assert!(state
        .opaque_statements
        .iter()
        .any(|item| item.target.is_none() && item.reason.contains("DROP TABLE CASCADE")));
}

#[test]
fn schema_qualified_sequence_ownership_survives_pg_dump_owner_statements() {
    let state = replay("coverage_sequence_ownership.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert_eq!(
        state.sequences[&("seq_scope".into(), "counter_seq".into())].owned_by,
        Some(("seq_scope".into(), "counters".into(), "other_id".into()))
    );
    let counters = state.relation("seq_scope", "counters").unwrap();
    assert!(counters.indexes.is_empty());
    let identity = state.relation("seq_scope", "explicit_identity").unwrap();
    assert_eq!(
        identity.columns[0].identity,
        Some(no_mistakes_postgres_sql::SchemaIdentityKind::Always)
    );
}

#[test]
fn conditional_schema_changes_keep_their_target_and_withhold_effects() {
    let state = replay("coverage_conditional_events.sql");
    let table = state.relation("public", "contingent").unwrap();
    assert!(table.columns[0].nullable);
    assert!(table.columns[0].identity.is_none());
    assert!(!table.check_constraints["positive"].validated);
    assert!(table.unique_constraints.is_empty());
    assert!(table.indexes.is_empty());
    assert!(table.comment.is_none());
    assert!(table.columns[1].comment.is_none());
    assert_eq!(state.opaque_statements.len(), 7);
    assert!(state.opaque_statements.iter().all(|item| item
        .target
        .as_ref()
        .is_some_and(|(schema, name)| schema == "public" && name == "contingent")));
    assert!(state
        .relation("public", "retained")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn validates_resolved_references_and_does_not_invent_missing_targets() {
    let state = replay("coverage_reference_validation.sql");
    let source = state.relation("public", "source").unwrap();
    let reference = &source.foreign_keys["checked_reference"];
    assert!(reference.validated);
    assert_eq!(reference.referenced_columns, ["id"]);
    assert!(source.comment.is_none() && source.comment_provenance.is_none());
    assert!(source.columns[0].comment.is_none() && source.columns[0].comment_provenance.is_none());
    for name in ["source_without_key", "source_without_target"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.foreign_keys.is_empty());
        assert!(!relation.coverage.constraints.is_proven());
    }
    assert!(state.relation("public", "external_target").is_none());
    assert!(source.coverage.all_proven());
}

#[test]
fn untracked_index_cascade_withholds_only_constraint_evidence() {
    let state = replay("coverage_untracked_index.sql");
    for name in ["one", "two"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.constraints.is_proven());
        assert!(relation.coverage.columns.is_proven());
    }
    assert_eq!(state.opaque_statements.len(), 1);
    assert!(state.opaque_statements[0].target.is_none());
    assert!(state.opaque_statements[0]
        .reason
        .contains("DROP INDEX CASCADE"));
}

#[test]
fn conditional_search_path_change_leaves_qualified_ddl_proven() {
    let state = replay("coverage_conditional_path.sql");
    assert!(state.relation("public", "maybe_private").is_none());
    assert!(state.relation("private_schema", "maybe_private").is_none());
    assert!(state
        .relation("public", "definitely_public")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(state.opaque_statements.len(), 1);
    assert!(state.opaque_statements[0]
        .reason
        .contains("unknown search_path"));
}

#[test]
fn index_rename_selects_the_qualified_owner() {
    let state = replay("coverage_qualified_index.sql");
    for (schema, index) in [
        ("public", "events_id_idx"),
        ("audit", "renamed_events_id_idx"),
    ] {
        let owner = state.relation(schema, "events").unwrap();
        assert!(owner.coverage.indexes.is_proven());
        assert_eq!(
            owner.indexes.keys().map(String::as_str).collect::<Vec<_>>(),
            [index]
        );
    }
    assert!(state.opaque_statements.is_empty());
}

#[test]
fn not_enforced_check_constraints_cannot_prove_validation() {
    let state = replay("not-enforced-checks.sql");
    let table = state.relation("public", "measurements").unwrap();
    assert!(!table.check_constraints["inline_positive"].validated);
    assert!(!table.check_constraints["table_positive"].validated);
    assert!(table.check_constraints["active_positive"].validated);
    assert!(!table.foreign_keys["fk_not_enforced"].validated);
    assert!(table.foreign_keys["fk_enforced"].validated);
}

#[test]
fn cascading_domain_and_extension_drops_invalidate_existing_relations() {
    let state = replay("cascading_domain_extension.sql");
    assert!(!state
        .coverage("public", "users", Category::Columns)
        .unwrap()
        .is_proven());
    assert!(!state
        .coverage("public", "users", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(!state
        .coverage("public", "ext_items", Category::Columns)
        .unwrap()
        .is_proven());
    assert!(state.opaque_statements.iter().any(|item| item
        .reason
        .contains("cascading domain, extension, or routine drop")));
}

#[test]
fn dropping_parent_keeps_detached_partition_and_drops_attached_child() {
    let state = replay("drop_parent_after_detach.sql");
    assert!(state.relation("public", "partition_parent").is_none());
    assert!(state.relation("public", "attached_child").is_none());
    let detached = state.relation("public", "detached_child").unwrap();
    assert!(detached.partition_of.is_none());
    assert!(detached.coverage.all_proven());
}
