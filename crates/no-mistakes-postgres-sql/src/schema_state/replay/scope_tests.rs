use super::scope::opaque_alter;
use crate::migration::extract_migration_facts;
use crate::schema_state::{SchemaProvenance, SqlQualifiedName, SqlSchemaEventKind as Kind};
use crate::{SchemaCoverageCategory as Category, SchemaState};

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

fn inherited(sql: &str) -> SchemaState {
    replay(&format!(
        "CREATE TABLE parent (id bigint, tags text[]); CREATE TABLE child (extra int) INHERITS (parent); {sql}"
    ))
}

#[test]
fn opaque_parent_alter_marks_descendant_columns_mutation_unknown() {
    let state = inherited(
        "DO $$ BEGIN IF pg_is_in_recovery() THEN ALTER TABLE parent ALTER COLUMN tags TYPE text USING tags[1]; END IF; END $$;",
    );
    for (table, expectation) in [("parent", true), ("child", true)] {
        let coverage = state
            .coverage("public", table, Category::Columns)
            .unwrap_or_else(|| panic!("{table} coverage"));
        assert_eq!(
            coverage.is_mutation_unknown(),
            expectation,
            "{table}: {coverage:?}"
        );
    }
}

#[test]
fn static_parent_alter_keeps_descendant_columns_proven() {
    let state = inherited("ALTER TABLE parent ALTER COLUMN tags TYPE text USING tags[1];");
    let coverage = state
        .coverage("public", "child", Category::Columns)
        .expect("child coverage");
    assert!(!coverage.is_mutation_unknown(), "{coverage:?}");
}

#[test]
fn opaque_alter_marks_only_non_only_descendants_mutation_unknown() {
    let facts = extract_migration_facts(
        "CREATE TABLE parent (id bigint, tags text[]); CREATE TABLE child (extra int) INHERITS (parent);",
    );
    let mut state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let kind = |only: bool| Kind::OpaqueAlter {
        table: SqlQualifiedName {
            schema: Some("public".to_string()),
            name: "parent".to_string(),
        },
        if_exists: false,
        only,
        categories: vec![Category::Columns],
        reason: "test conditional alter".to_string(),
        partition: None,
        invalidate_incoming_foreign_keys: false,
        rename_target: None,
        attaches_partition: false,
        displaced_columns: Vec::new(),
        introduced_column: None,
        preserves_namespace: false,
    };
    opaque_alter(
        &mut state,
        &kind(false),
        &SchemaProvenance::new("01.sql", 5),
    );
    let child = state
        .coverage("public", "child", Category::Columns)
        .expect("child coverage");
    assert!(child.is_mutation_unknown(), "cascading alter: {child:?}");

    let facts = extract_migration_facts(
        "CREATE TABLE parent (id bigint, tags text[]); CREATE TABLE child (extra int) INHERITS (parent);",
    );
    let mut state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    opaque_alter(&mut state, &kind(true), &SchemaProvenance::new("01.sql", 5));
    let child = state
        .coverage("public", "child", Category::Columns)
        .expect("child coverage");
    assert!(!child.is_mutation_unknown(), "ONLY alter: {child:?}");
}

#[test]
fn displaced_comments_follow_only_and_search_path_scope() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-catalog-supplement/",
        "schema-gap-policy/comment-overlay/scope.sql"
    ));
    let state = replay(sql);
    for (table, expected) in [
        ("bins", vec![true, true, false]),
        ("small_bins", vec![true, true, false]),
        ("local_bins", vec![false, true, false]),
        ("shared_bins", vec![false, true, false]),
        ("other", vec![true]),
    ] {
        let relation = state.relation("public", table).unwrap();
        let uncertain: Vec<_> = relation
            .columns
            .iter()
            .map(|column| column.comment_uncertain.is_some())
            .collect();
        assert_eq!(uncertain, expected, "{table}");
    }
}

#[test]
fn replay_regression_cascade_overloads() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/replay-row-overload-cascade.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("cascade.sql", &facts)]);
    let mut report = format!(
        "early.status possibly removed={}\n",
        state
            .possibly_removed_tables
            .contains(&("early".into(), "status".into()))
    );
    for (key, function) in &state.functions {
        report.push_str(&format!(
            "{}.{}({}) proven={}\n",
            key.schema,
            key.name,
            key.argument_types.join(", "),
            function.has_proven_definition()
        ));
    }
    insta::assert_snapshot!("cascade_overloads", report);
}

#[test]
fn replay_regression_partition_rename() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/namespace_partition_rename.sql"
    ));
    let facts = extract_migration_facts(sql);
    // Inspect the live index before end-of-file cleanup can mask stale entries.
    let mut state = super::steps::init_state(&[("rename.sql", &facts)]);
    super::replay_file(
        &mut state,
        &mut super::columns::ReplayContext::default(),
        "rename.sql",
        facts.ddl_facts(),
        0,
        false,
    );
    for name in ["original", "renamed"] {
        assert!(state
            .index_owner_names("public", "original_id_idx")
            .unwrap()
            .contains(name));
    }
    assert!(
        state.relations[&("public".into(), "other_table".into())].indexes["other_table_id_idx"]
            .name_uncertain
    );
    assert_eq!(
        state.namespace_index,
        crate::schema_state::namespace_index::SchemaNamespaceIndex::from_relations(
            &state.relations
        )
    );
}
