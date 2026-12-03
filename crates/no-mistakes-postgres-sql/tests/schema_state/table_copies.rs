use super::*;

#[test]
fn table_creation_copies_only_the_requested_definition_facts() {
    let files = load_sql_files(&fixture_dir("ddl-table-copies"), &["01_table_copies.sql"]);
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let copied = state.relation("public", "copy_from_template").unwrap();
    assert!(copied.coverage.all_proven());
    assert_eq!(
        copied
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["extra_before", "id", "code", "score", "extra_after"]
    );
    assert_eq!(copied.columns[1].identity, Some(SchemaIdentityKind::Always));
    assert_eq!(copied.columns[2].default_expression, None);
    assert_eq!(
        copied.columns[3].generated_expression.as_deref(),
        Some("code + 1")
    );
    assert_eq!(copied.columns[3].comment.as_deref(), Some("Derived value"));
    assert_eq!(copied.columns[3].provenance.line, 12);
    assert!(copied.check_constraints.contains_key("local_score"));
    assert!(copied.check_constraints.contains_key("positive_code"));
    assert!(copied.indexes["copy_from_template_score_idx"].keys[0].descending);
    assert_eq!(
        copied.primary_key.as_ref().unwrap().name,
        "copy_from_template_pkey"
    );
    assert!(copied
        .unique_constraints
        .contains_key("copy_from_template_code_key"));
    assert!(state
        .sequences
        .contains_key(&("public".into(), "copy_from_template_id_seq".into())));

    let plain = state.relation("public", "copy_plain").unwrap();
    assert_eq!(plain.columns[0].identity, None);
    assert!(!plain.columns[0].nullable);
    assert_eq!(plain.columns[1].default_expression, None);
    assert_eq!(plain.columns[2].generated_expression, None);
    assert_eq!(plain.columns[2].comment, None);
    assert!(plain.check_constraints.is_empty());
    assert!(plain.indexes.is_empty());
    let defaults = state.relation("public", "copy_defaults").unwrap();
    assert_eq!(defaults.columns[1].default_expression.as_deref(), Some("5"));

    let inherits = state.relation("public", "copy_inherited").unwrap();
    assert!(inherits.coverage.all_proven());
    assert_eq!(inherits.columns[0].identity, None);
    assert_eq!(inherits.columns[0].inheritance_count, 1);
    assert_eq!(inherits.columns[1].default_expression.as_deref(), Some("9"));
    assert!(inherits.columns[1].local);
    assert_eq!(
        inherits.columns[2].generated_expression.as_deref(),
        Some("code + 1")
    );
    assert_eq!(inherits.columns[2].comment, None);
    assert_eq!(
        inherits.check_constraints.keys().collect::<Vec<_>>(),
        &["positive_code"]
    );
    assert!(inherits.indexes.is_empty());

    let partition = state.relation("public", "copy_partition_child").unwrap();
    assert!(partition.coverage.all_proven());
    assert_eq!(
        partition.columns[0].identity,
        Some(SchemaIdentityKind::Always)
    );
    assert_eq!(
        partition.columns[1].default_expression.as_deref(),
        Some("8")
    );
    assert_eq!(partition.columns[1].data_type, "integer");
    assert!(!partition.columns[1].local);
    assert_eq!(
        partition.primary_key.as_ref().unwrap().name,
        "copy_partition_child_pkey"
    );
    assert!(partition.check_constraints.contains_key("positive_value"));
    assert!(partition.indexes["copy_partition_child_value_idx"].keys[0].descending);
}

#[test]
fn composed_table_sources_keep_ordinals_inheritance_and_uncertainty() {
    use SchemaCoverageCategory as Cat;
    let files = load_sql_files(
        &fixture_dir("ddl-table-copies"),
        &["02_composed_sources.sql"],
    );
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    let copy = state.relation("public", "copy_combined").unwrap();
    assert_eq!(
        copy.columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["prefix", "shared", "left_value", "third_value", "suffix"]
    );
    let inherits = state.relation("public", "multi_parent").unwrap();
    assert!(inherits.coverage.all_proven());
    assert_eq!(
        inherits
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["shared", "left_value", "right_value", "third_value"]
    );
    assert_eq!(inherits.columns[0].inheritance_count, 2);
    assert!(inherits.columns[0].local);
    assert_eq!(inherits.columns[0].default_expression.as_deref(), Some("5"));
    assert!(!inherits.columns[2].nullable);
    let merged = state.relation("public", "combined_inheritance").unwrap();
    assert_eq!(merged.columns.len(), 3);
    assert_eq!(merged.columns[0].default_expression.as_deref(), Some("3"));
    assert_eq!(merged.columns[0].inheritance_count, 1);
    assert!(merged.columns[0].local);

    for category in [Cat::Columns, Cat::Constraints, Cat::Indexes] {
        assert!(!proven(&state, "opaque_copy", category));
    }
    assert!(proven(&state, "opaque_copy", Cat::Partitions));
    assert!(!proven(&state, "opaque_parent", Cat::Partitions));
    assert!(proven(&state, "opaque_parent", Cat::Indexes));
    assert!(proven(&state, "copy_third", Cat::Columns));
}

#[test]
fn copy_modifiers_keep_postgres_precedence_and_array_delimiters() {
    let files = load_sql_files(
        &fixture_dir("ddl-table-copies"),
        &["03_modifier_precedence.sql"],
    );
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    assert!(state.relation("pg_temp", "copy_modifier_temp").is_none());
    let copied = state.relation("public", "copy_modifier_composed").unwrap();
    assert_eq!(
        copied
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["local_before", "Id", "score", "points", "local_after"]
    );
    assert_eq!(copied.columns[2].default_expression.as_deref(), Some("7"));
    assert!(copied.columns[2].comment.is_none());
    assert!(copied.columns[2].comment_provenance.is_none());
    assert!(copied.columns[3].generated.is_none());
    assert!(copied
        .check_constraints
        .contains_key("copy_modifier_positive"));
    assert!(copied.indexes.is_empty());
}

#[test]
fn malformed_like_modifiers_cannot_prove_copy_contents() {
    let files = load_sql_files(
        &fixture_dir("ddl-table-copies"),
        &["04_invalid_options.sql"],
    );
    let facts = files[0].1.ddl_facts();
    assert_eq!(
        facts
            .unanalyzable_statements
            .iter()
            .filter(|failure| !failure.valid_unsupported)
            .map(|failure| failure.line)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    let state = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    assert!(state.relations.is_empty());
}
