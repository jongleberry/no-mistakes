use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaCoverageCategory as Cat, SchemaIdentityKind,
};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-table-copy-matrix"), files);
    let refs: Vec<_> = loaded
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn copied_table_facts_follow_the_search_path_and_explicit_qualification() {
    let state = replay(&["01_scoped_copies.sql"]);
    assert!(state.opaque_statements.is_empty());
    let bare = state.relation("public", "bare_copy").unwrap();
    assert!(bare.coverage.all_proven());
    assert_eq!(bare.columns[0].name, "from_a");
    assert_eq!(bare.columns[0].default_expression.as_deref(), Some("1"));
    let qualified = state.relation("public", "qualified_copy").unwrap();
    assert!(qualified.coverage.all_proven());
    assert_eq!(qualified.columns[0].name, "from_b");
    assert_eq!(
        qualified.columns[0].default_expression.as_deref(),
        Some("'b'")
    );
    assert_eq!(
        qualified.columns[0].comment.as_deref(),
        Some("Qualified source")
    );
    assert!(qualified.unique_constraints.is_empty());
    assert!(qualified.indexes.is_empty());

    let unknown = state.relation("public", "unobserved_copy").unwrap();
    assert!(unknown.columns.is_empty());
    assert!(!unknown.coverage.columns.is_proven());
    assert!(!unknown.coverage.constraints.is_proven());
    assert!(unknown.coverage.indexes.is_proven());
    let inherited = state.relation("public", "unobserved_parent").unwrap();
    assert!(inherited.inherited_from.is_empty());
    assert!(!inherited.coverage.partitions.is_proven());
    assert!(!inherited.coverage.constraints.is_proven());
    assert!(inherited.coverage.indexes.is_proven());

    for name in ["from_query", "from_query_parent"] {
        let destination = state.relation("public", name).unwrap();
        assert_eq!(destination.columns[0].name, "extra");
        assert_eq!(destination.columns.len(), 1);
        assert!(!destination.coverage.columns.is_proven());
        assert!(destination.coverage.constraints.is_proven());
        assert!(destination.coverage.indexes.is_proven());
    }
}

#[test]
fn qualified_copy_can_resolve_while_the_session_search_path_is_unknown() {
    let state = replay(&["02_search_path_unknown.sql"]);
    let qualified = state.relation("public", "qualified_after_setting").unwrap();
    assert_eq!(qualified.columns[0].name, "id");
    assert!(state.relation("public", "bare_after_setting").is_none());
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(state.opaque_statements[0].line, 6);
    assert_eq!(state.opaque_statements[0].target, None);
}

#[test]
fn inherited_checks_keep_locality_and_explicit_defaults_override_conflicts() {
    let state = replay(&["03_inherited_constraints.sql"]);
    assert!(state.opaque_statements.is_empty());
    let merged = state.relation("public", "merged_defaults").unwrap();
    assert!(merged.coverage.all_proven());
    assert_eq!(merged.columns[0].inheritance_count, 2);
    assert_eq!(
        merged.columns[0].default_expression.as_deref(),
        Some("NULL")
    );
    assert_eq!(merged.check_constraints.len(), 1);
    let merged_check = &merged.check_constraints["same_bound"];
    assert_eq!(merged_check.inheritance_count, 2);
    assert!(!merged_check.local);

    let local = state.relation("public", "local_constraint").unwrap();
    assert!(local.coverage.all_proven());
    assert_eq!(local.check_constraints.len(), 1);
    assert!(local.check_constraints["same_bound"].local);
    assert_eq!(local.check_constraints["same_bound"].inheritance_count, 1);

    let merged_spelling = state.relation("public", "merged_spelling").unwrap();
    assert!(!merged_spelling.coverage.columns.is_proven());
    assert!(!merged_spelling.coverage.constraints.is_proven());
    assert!(merged_spelling.coverage.partitions.is_proven());
    let local_spelling = state.relation("public", "local_spelling").unwrap();
    assert!(local_spelling.coverage.columns.is_proven());
    assert!(!local_spelling.coverage.constraints.is_proven());
    assert!(local_spelling.coverage.partitions.is_proven());
}

#[test]
fn local_generation_and_copied_attributes_apply_to_inherited_columns() {
    let state = replay(&["03_inherited_constraints.sql"]);
    let child = state.relation("public", "generated_override").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(child.columns.len(), 3);
    assert_eq!(child.columns[0].identity, Some(SchemaIdentityKind::Always));
    assert_eq!(child.columns[1].default_expression.as_deref(), Some("3"));
    assert_eq!(child.columns[1].comment.as_deref(), Some("Copied comment"));
    assert_eq!(
        child.columns[2].generated_expression.as_deref(),
        Some("amount + 2")
    );
    assert!(child
        .columns
        .iter()
        .all(|column| column.local && column.inheritance_count == 1));
    let sequence = &state.sequences[&("public".into(), "generated_override_id_seq".into())];
    assert_eq!(
        sequence.owned_by,
        Some(("public".into(), "generated_override".into(), "id".into()))
    );
}

#[test]
fn dropping_a_relation_withholds_a_later_parents_inherited_default() {
    const SETUP: &str = "04_default_setup.sql";
    const DROP: &str = "05_drop_default_target.sql";
    let before = replay(&[SETUP]);
    let child = before.relation("public", "inherited_default").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(child.columns[0].inheritance_count, 2);
    assert!(child.columns[0].default_expression.is_some());

    let after = replay(&[SETUP, DROP]);
    for relation in ["second_parent", "inherited_default"] {
        assert!(
            matches!(
                after.coverage("public", relation, Cat::Columns),
                Some(CategoryCoverage::Unknown { file, line: 1, .. }) if file == DROP
            ),
            "{relation}: {:?}",
            after.coverage("public", relation, Cat::Columns)
        );
        assert_eq!(
            after.coverage("public", relation, Cat::Constraints),
            Some(&CategoryCoverage::Proven)
        );
    }
    assert!(after
        .relation("public", "first_parent")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn ast_only_extraction_honors_native_like_default_options() {
    use no_mistakes_postgres_sql::migration::extract_from_parsed_with_failures;
    use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

    let file = "06_ast_only_copies.sql";
    let sql = std::fs::read_to_string(fixture_dir("ddl-table-copy-matrix").join(file)).unwrap();
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, &sql).unwrap();
    let facts = extract_from_parsed_with_failures(&sql, &statements, &[], &[], &[], None, true);
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    for (name, line, default) in [
        ("with_defaults", 3, Some("'kept'")),
        ("without_defaults", 4, None),
    ] {
        let relation = state.relation("copy_fallback", name).unwrap();
        assert!(relation.coverage.all_proven());
        assert_eq!(relation.columns.len(), 2);
        assert_eq!(relation.columns[1].name, "payload");
        assert_eq!(relation.columns[1].default_expression.as_deref(), default);
        assert_eq!(relation.columns[1].provenance.line, line);
        assert!(relation.indexes.is_empty());
    }
}
