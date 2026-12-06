use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-not-null-and-links"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn dropping_unmodeled_not_null_constraints_withholds_nullability() {
    const FILE: &str = "01_not_null_drops.sql";
    let state = replay(&[FILE]);
    for (table, at) in [
        ("named_owner", 8),
        ("generated_owner", 9),
        ("generated_child", 9),
    ] {
        assert!(
            matches!(
                state.coverage("public", table, Cat::Columns),
                Some(CategoryCoverage::Unknown { file, line, .. }) if file == FILE && *line == at
            ),
            "{table}"
        );
        assert!(state
            .relation("public", table)
            .unwrap()
            .coverage
            .constraints
            .is_proven());
    }
    assert!(state
        .relation("public", "unaffected")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .relation("public", "named_owner")
        .unwrap()
        .check_constraints
        .contains_key("id_positive"));
}

#[test]
fn removing_a_parent_promotes_only_an_orphaned_not_null_constraint() {
    let state = replay(&["02_no_inherit.sql"]);
    for (table, retained_parent, nullable) in [
        ("orphaned", "optional", false),
        ("retained", "still_mandatory", true),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.all_proven());
        assert_eq!(relation.columns[0].inheritance_count, 1);
        assert_eq!(relation.columns[0].nullable, nullable, "{table}");
        assert_eq!(
            relation.inherited_from,
            [("public".into(), retained_parent.into())]
        );
    }
}

#[test]
fn unresolved_parent_withholds_attachment_evidence_on_the_known_branch() {
    let state = replay(&["03_external_attachment.sql"]);
    for table in ["attachment_candidate", "attachment_leaf"] {
        let relation = state.relation("public", table).unwrap();
        for category in [
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Partitions,
            Cat::Triggers,
        ] {
            assert!(
                !relation.coverage.category(category).is_proven(),
                "{table}: {category:?}"
            );
        }
        assert!(relation.coverage.rls.is_proven());
    }
    assert!(state
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(
        state.opaque_statements[0].target,
        Some(("public".into(), "attachment_candidate".into()))
    );
}

#[test]
fn validating_a_partition_fk_follows_linked_names_even_with_only() {
    const SETUP: &str = "04_fk_setup.sql";
    for (state, validated) in [
        (replay(&[SETUP]), false),
        (replay(&[SETUP, "05_validate_fk.sql"]), true),
    ] {
        for (table, key) in [
            ("fk_root", "linked_fk"),
            ("fk_middle", "linked_fk"),
            ("fk_leaf", "linked_fk_1"),
            ("ordinary_fk", "independent_fk"),
        ] {
            let relation = state.relation("public", table).unwrap();
            assert!(relation.coverage.constraints.is_proven());
            assert_eq!(
                relation.foreign_keys[key].validated,
                validated && table != "ordinary_fk"
            );
        }
    }
}

#[test]
fn unresolved_partition_fk_withholds_descendant_constraints() {
    let state = replay(&["06_external_fk.sql"]);
    for table in ["external_fk_root", "external_fk_leaf"] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.coverage.constraints.is_proven());
        assert!(relation.coverage.columns.is_proven());
        assert!(relation.coverage.partitions.is_proven());
    }
    assert!(state
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .all_proven());
}
