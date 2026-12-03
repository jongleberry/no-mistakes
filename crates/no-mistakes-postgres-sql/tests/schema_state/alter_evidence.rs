use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SchemaRelation};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-evidence"), files);
    let input: Vec<_> = loaded
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&input)
}

fn unknown_categories(relation: &SchemaRelation) -> Vec<Cat> {
    Cat::ALL
        .into_iter()
        .filter(|category| !relation.coverage.category(*category).is_proven())
        .collect()
}

#[test]
fn leaves_external_index_promotions_and_conditional_renames_uncertain() {
    let state = replay(&["1_index_owners.sql", "3_promote_indexes.sql"]);
    let primary = state.relation("public", "promoting_primary").unwrap();
    assert_eq!(
        unknown_categories(primary),
        [Cat::Columns, Cat::Constraints, Cat::Indexes]
    );
    assert!(primary.primary_key.is_none());
    let unique = state.relation("public", "promoting_unique").unwrap();
    assert_eq!(unknown_categories(unique), [Cat::Constraints, Cat::Indexes]);
    assert!(unique.unique_constraints.is_empty());

    let cases = [
        (8, &[Cat::Constraints, Cat::Indexes][..]),
        (11, &[Cat::Indexes][..]),
    ];
    for (line, categories) in cases {
        let statement = state
            .opaque_statements
            .iter()
            .find(|statement| statement.line == line)
            .unwrap();
        assert_eq!(
            statement.target,
            Some(("public".into(), "known_index_owner".into()))
        );
        assert_eq!(statement.categories, categories);
    }
    let owner = state.relation("public", "known_index_owner").unwrap();
    assert_eq!(owner.indexes.len(), 2);
    assert!(owner.indexes.contains_key("standalone_index"));
    assert!(owner.indexes.contains_key("known_index_owner_pkey"));
    assert!(state
        .relation("public", "unrelated_index_owner")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(state.opaque_statements.len(), 4);
}

#[test]
fn preserves_uncertainty_for_a_rename_of_an_external_index() {
    let state = replay(&["1_index_owners.sql", "4_rename_external_indexes.sql"]);
    let statements: Vec<_> = state
        .opaque_statements
        .iter()
        .map(|statement| {
            assert!(statement.target.is_none());
            assert_eq!(statement.categories, [Cat::Constraints, Cat::Indexes]);
            statement.line
        })
        .collect();
    assert_eq!(statements, [1, 2]);
    let owner = state.relation("public", "unrelated_index_owner").unwrap();
    assert_eq!(unknown_categories(owner), [Cat::Constraints, Cat::Indexes]);
}

#[test]
fn drops_only_owned_columns_and_keeps_independent_inherited_evidence() {
    let state = replay(&["5_column_dependencies.sql"]);
    let unenumerated = state.relation("public", "unenumerated").unwrap();
    assert_eq!(
        unknown_categories(unenumerated),
        [
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Triggers,
            Cat::Rls
        ]
    );
    for prefix in ["dropping_only", "local_column"] {
        let relation = |suffix| {
            state
                .relation("public", &format!("{prefix}_{suffix}"))
                .unwrap()
        };
        assert!(relation("parent").columns.is_empty());
        let child_column = &relation("child").columns[0];
        assert_eq!(child_column.name, "local_value");
        assert!(child_column.local);
        assert_eq!(child_column.inheritance_count, 0);
        let grandchild_column = &relation("grandchild").columns[0];
        assert_eq!(grandchild_column.name, "local_value");
        assert_eq!(grandchild_column.inheritance_count, 1);
    }
    let column = |table| &state.relation("public", table).unwrap().columns[0];
    assert!(column("nullable_parent").nullable);
    assert!(!column("retained_nullability").nullable);
    assert!(column("changed_nullability").nullable);
    assert_eq!(
        column("changed_nullability").default_expression.as_deref(),
        Some("1")
    );
    assert!(!column("nullability_grandchild").nullable);
    assert_eq!(column("nullability_grandchild").default_expression, None);
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "sequence_owner_id_seq".into())));
    let dependent = state.relation("public", "uses_sequence").unwrap();
    assert_eq!(unknown_categories(dependent), [Cat::Columns]);
    assert!(state
        .relation("public", "independent_columns")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn merges_local_inherited_definitions_and_marks_spelling_conflicts_uncertain() {
    let state = replay(&["6_inherited_definitions.sql"]);
    let relation = |table| state.relation("inherited_evidence", table).unwrap();
    let child = relation("check_child");
    let check = &child.check_constraints["positive_id"];
    assert!(check.local);
    assert_eq!(check.inheritance_count, 1);
    assert!(child.coverage.constraints.is_proven());
    assert_eq!(
        unknown_categories(relation("check_child_parentheses")),
        [Cat::Constraints]
    );

    let child = relation("column_child");
    assert_eq!(unknown_categories(child), [Cat::Columns]);
    let status = child
        .columns
        .iter()
        .find(|column| column.name == "status")
        .unwrap();
    assert!(status.local);
    assert_eq!(status.inheritance_count, 1);
    let parent = relation("column_parent");
    assert!(parent.coverage.all_proven());
    assert!(parent.columns.iter().any(|column| column.name == "status"));
}

#[test]
fn resolves_unqualified_sequence_owners_only_with_a_known_search_path() {
    let state = replay(&["7_sequences.sql"]);
    let sequence = |name: &str| {
        state
            .sequences
            .get(&("sequence_evidence".into(), name.into()))
    };
    let owner = Some((
        "sequence_evidence".into(),
        "owner_table".into(),
        "id".into(),
    ));
    let first = sequence("first_seq").unwrap();
    assert_eq!(first.owned_by, owner);
    assert_eq!(first.provenance.line, 4);
    assert!(sequence("absent_seq").is_none());
    assert_eq!(sequence("scope_seq").unwrap().owned_by, None);
    assert!(sequence("unresolved_seq").is_none());
    assert_eq!(sequence("resolved_seq").unwrap().owned_by, owner);
    let lines: Vec<_> = state
        .opaque_statements
        .iter()
        .map(|statement| statement.line)
        .collect();
    assert!(state
        .sequences
        .contains_key(&("public".into(), "shadowed_seq".into())));
    assert!(!state
        .sequences
        .contains_key(&("pg_temp".into(), "shadowed_seq".into())));
    assert_eq!(lines, [11, 12]);
}

#[test]
fn keeps_the_existing_index_and_withholds_a_name_for_an_unresolved_expression() {
    let state = replay(&["8_index_definitions.sql"]);
    let indexed_columns = state.relation("public", "indexed_columns").unwrap();
    assert!(indexed_columns.coverage.indexes.is_proven());
    assert_eq!(indexed_columns.indexes.len(), 1);
    let index = &indexed_columns.indexes["index_collision"];
    assert_eq!(index.keys[0].column.as_deref(), Some("id"));
    assert_eq!(index.provenance.line, 2);

    let expression_owner = state.relation("public", "expression_owner").unwrap();
    assert_eq!(unknown_categories(expression_owner), [Cat::Indexes]);
    assert!(expression_owner.indexes.is_empty());
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(state.opaque_statements[0].line, 6);
}

#[test]
fn compatibility_replays_qualified_sequence_ownership_and_identity_options() {
    use no_mistakes_postgres_sql::{parse_postgres_sql, SchemaIdentityKind};
    use sqlparser::ast::Statement;

    let file = "8_sequence_compatibility.sql";
    let directory = fixture_dir("ddl-alter-evidence");
    let sql = std::fs::read_to_string(directory.join(file)).unwrap();
    let parsed = parse_postgres_sql(&sql).unwrap();
    let Some(identity @ Statement::AlterTable(_)) = parsed.last() else {
        panic!("expected the final identity change to remain an ALTER TABLE");
    };
    let identity = identity.to_string();
    assert!(identity.contains("START WITH 7"));
    assert!(identity.contains("INCREMENT BY 2"));

    let loaded = load_sql_files(&directory, &[file]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(state.opaque_statements.is_empty());
    let key = |name: &str| (String::from("sequence_compat"), String::from(name));
    assert_eq!(
        state.sequences[&key("Owned Sequence")].owned_by,
        Some((
            "sequence_compat".into(),
            "Owning Table".into(),
            "Row ID".into()
        ))
    );
    assert_eq!(state.sequences[&key("detached")].owned_by, None);
    assert!(!state.sequences.contains_key(&key("absent")));
    let table = state
        .relation("sequence_compat", "identity_holder")
        .unwrap();
    assert_eq!(table.columns[0].identity, Some(SchemaIdentityKind::Always));
}

#[test]
fn malformed_sequence_clauses_report_failures_without_detaching_ownership() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-alter-evidence"),
        &["8_sequence_compatibility.sql", "9_sequence_malformed.sql"],
    );
    let failures: Vec<_> = loaded[1]
        .1
        .ddl_facts()
        .unanalyzable_statements
        .iter()
        .map(|statement| (statement.line, statement.valid_unsupported))
        .collect();
    assert_eq!(
        failures,
        [(1, false), (2, false), (3, false), (4, false), (5, false)]
    );
    let state = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    assert_eq!(
        state.sequences[&("sequence_compat".into(), "Owned Sequence".into())].owned_by,
        Some((
            "sequence_compat".into(),
            "Owning Table".into(),
            "Row ID".into()
        ))
    );
    assert!(state
        .relation("sequence_compat", "after_bad_sequence")
        .is_some());
}
