use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-partition-scope-matrix"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn disinheriting_multiple_parents_only_localizes_the_last_shared_check() {
    const FIRST: &str = "01_remove_one_parent.sql";
    for (state, remaining) in [
        (replay(&[FIRST]), 1),
        (replay(&[FIRST, "02_remove_last_parent.sql"]), 0),
    ] {
        let child = state.relation("public", "inherited_target").unwrap();
        assert!(child.coverage.all_proven());
        assert_eq!(child.inherited_from.len(), remaining);
        assert_eq!(child.columns[0].inheritance_count, remaining);
        let shared = &child.check_constraints["shared"];
        assert_eq!(shared.inheritance_count, remaining);
        assert_eq!(shared.local, remaining == 0);
        let own = &child.check_constraints["local_only"];
        assert_eq!(own.definition, "CHECK (id <> 2)");
        assert_eq!(own.inheritance_count, 0);
        assert!(own.local);
    }
}

#[test]
fn removing_an_unobserved_parent_withholds_only_inheritance_coverage() {
    const SETUP: &str = "03_external_inheritance_setup.sql";
    const REMOVE: &str = "05_remove_external_parent.sql";
    let partial = replay(&[SETUP, REMOVE]);
    let child = partial.relation("public", "external_child").unwrap();
    assert!(matches!(
        child.coverage.partitions,
        CategoryCoverage::Unknown { ref file, line: 1, .. } if file == REMOVE
    ));
    assert!(child.coverage.columns.is_proven());
    assert!(child.coverage.constraints.is_proven());
    assert!(child.check_constraints.contains_key("local_check"));
    assert!(partial
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .all_proven());

    let complete = replay(&[SETUP, "04_external_inheritance_history.sql", REMOVE]);
    let child = complete.relation("public", "external_child").unwrap();
    assert!(child.coverage.all_proven());
    assert!(child.inherited_from.is_empty());
    assert_eq!(child.columns[0].inheritance_count, 0);
}

#[test]
fn disinheritance_with_an_unqualified_parent_depends_on_search_path() {
    let state = replay(&["06_dynamic_inheritance.sql"]);
    let child = state.relation("inheritance_scope", "child").unwrap();
    assert!(!child.coverage.partitions.is_proven());
    assert!(!child.coverage.constraints.is_proven());
    assert!(child.coverage.indexes.is_proven());
    assert_eq!(
        child.inherited_from,
        [("inheritance_scope".into(), "parent".into())]
    );
    let opaque = &state.opaque_statements[0];
    assert_eq!(opaque.line, 5);
    assert_eq!(opaque.target, None);
    assert_eq!(
        opaque.categories,
        [Cat::Partitions, Cat::Columns, Cat::Constraints]
    );
}

#[test]
fn detaching_a_nested_leaf_does_not_revalidate_its_index_ancestors() {
    let state = replay(&["07_nested_pending_indexes.sql"]);
    for table in ["ancestor", "index_branch"] {
        let relation = state.relation("public", table).unwrap();
        assert!(
            matches!(
                relation.coverage.indexes,
                CategoryCoverage::Unknown { line: 6, .. }
            ),
            "{table}"
        );
        assert!(relation.coverage.partitions.is_proven(), "{table}");
    }
    let branch = state.relation("public", "index_branch").unwrap();
    assert_eq!(
        branch.indexes["pending_branch"].partition_of,
        Some((
            "public".into(),
            "ancestor".into(),
            "pending_ancestor".into()
        ))
    );
    let leaf = state.relation("public", "index_leaf").unwrap();
    assert!(leaf.coverage.all_proven());
    assert!(leaf.partition_of.is_none());
    assert!(leaf.indexes.is_empty());
}

#[test]
fn explicitly_attaching_an_existing_primary_key_index_preserves_coverage() {
    let state = replay(&["08_reattach_constraint_index.sql"]);
    let leaf = state.relation("public", "keyed_leaf").unwrap();
    assert!(leaf.coverage.all_proven());
    assert_eq!(leaf.primary_key.as_ref().unwrap().name, "keyed_leaf_pkey");
    let index = &leaf.indexes["keyed_leaf_pkey"];
    assert!(index.constraint_backed);
    assert_eq!(
        index.partition_of,
        Some((
            "public".into(),
            "keyed_root".into(),
            "keyed_root_pkey".into()
        ))
    );
}
