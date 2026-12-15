#[path = "second_alter_review.rs"]
mod second_alter_review;

#[path = "attachment_evidence.rs"]
mod attachment_evidence;

use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-inherited-alter"), files);
    let facts: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&facts)
}

#[test]
fn drops_columns_and_constraints_in_parent_before_child_order() {
    let state = replay(&["1_drop_and_validate.sql"]);
    for name in ["diamond_root", "zz_diamond_middle", "aa_diamond_leaf"] {
        let table = state.relation("public", name).unwrap();
        assert!(table.coverage.all_proven());
        assert_eq!(
            table
                .columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>(),
            ["id"]
        );
        assert!(table.check_constraints.is_empty());
    }
}

#[test]
fn validating_a_check_validates_its_inherited_copies() {
    let beginning = "1_drop_and_validate.sql";
    let before = replay(&[beginning]);
    let after = replay(&[beginning, "2_validate.sql"]);
    for name in ["check_parent", "check_child", "check_grandchild"] {
        let validated = |state: &SchemaState| {
            let table = state.relation("public", name).unwrap();
            assert!(table.coverage.constraints.is_proven());
            table.check_constraints["positive_id"].validated
        };
        assert!(!validated(&before), "{name}");
        assert!(validated(&after), "{name}");
    }
}

#[test]
fn only_not_null_preserves_local_constraints_and_tracks_inheritability() {
    let state = replay(&["3_only_nullability.sql"]);
    for (name, nullable) in [
        ("only_set_parent", false),
        ("only_set_existing", true),
        ("only_set_later", true),
        ("only_without_children", false),
        ("later_inherits_not_null", false),
        ("only_drop_parent", true),
        ("only_drop_child", false),
        ("only_drop_grandchild", false),
        ("first_parent", true),
        ("second_parent", true),
        ("multiple_parents", true),
    ] {
        let table = state.relation("public", name).unwrap();
        assert!(table.coverage.columns.is_proven());
        assert_eq!(table.columns[0].nullable, nullable, "{name}");
    }
}

#[path = "third_alter_review.rs"]
mod third_alter_review;

#[path = "alter_coverage_matrix.rs"]
mod alter_coverage_matrix;

#[path = "not_null_and_partition_links.rs"]
mod not_null_and_partition_links;

#[path = "final_partitions.rs"]
mod final_partitions;

#[path = "review_5414_alter.rs"]
mod review_5414_alter;

#[test]
fn builtin_array_aliases_survive_an_unrelated_type_drop() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-array-columns/fixture/builtin-array-type-identity/migrations",
    );
    let loaded = super::load_sql_files(&dir, &["01_bindings.sql", "02_widths.sql"]);
    let files: Vec<_> = loaded
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();
    let state = SchemaState::from_named_files(&files);
    let bare = state.relation("public", "glyph_bare").unwrap();
    assert!(bare.coverage.columns.is_proven());
    assert_eq!(bare.columns[0].catalog_array.as_deref(), Some("uuid[]"));
    let drafts = state.relation("public", "glyph_drafts").unwrap();
    assert!(drafts.coverage.columns.is_proven());
    assert_eq!(drafts.columns.len(), 3);
    assert!(drafts.columns[0].catalog_array.is_some());
    assert!(drafts.columns[2].catalog_array.is_some());
    let child = state.relation("public", "glyph_child").unwrap();
    assert!(child.coverage.columns.is_proven());
    assert_eq!(child.columns[0].data_type, "pg_catalog._uuid");
    assert_eq!(child.columns[0].catalog_data_type(), "uuid[]");
    let added = state.relation("public", "add_child").unwrap();
    assert!(added.coverage.columns.is_proven());
    assert_eq!(added.columns[0].data_type, "pg_catalog._uuid[]");
    assert_eq!(added.columns[0].catalog_data_type(), "uuid[]");
    let widths = &state.relation("public", "glyph_widths").unwrap().columns;
    let intervals: Vec<_> = widths[4..]
        .iter()
        .map(|col| col.catalog_data_type())
        .collect();
    assert_eq!(
        intervals,
        [
            "interval(3)[]",
            "interval day to second(5)[]",
            "interval day[]",
            "interval[]"
        ]
    );
}

#[test]
fn builtin_array_invalid_interval_modifiers_stay_unconfirmed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-array-columns/fixture/builtin-array-type-identity/migrations",
    );
    let loaded = super::load_sql_files(&dir, &["04_invalid_intervals.sql"]);
    let files: Vec<_> = loaded
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();
    let state = SchemaState::from_named_files(&files);
    let table = state.relation("public", "glyph_invalid_intervals").unwrap();
    assert_eq!(table.columns.len(), 2);
    assert!(table.columns.iter().all(|col| col.catalog_array.is_none()));
}

#[test]
fn conflicting_inherited_array_bindings_stay_unproven() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-array-columns/fixture/builtin-array-type-identity/migrations",
    );
    let loaded = load_sql_files(&dir, &["06_conflicts.sql"]);
    let (path, facts) = &loaded[0];
    let state = SchemaState::from_named_files(&[(path.as_str(), facts)]);
    for name in ["length_child", "shadow_child"] {
        let child = state.relation("public", name).unwrap();
        assert!(!child.coverage.columns.is_proven(), "{name}");
    }
}
