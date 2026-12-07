use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::CategoryCoverage;

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-review-5414-alter"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn dropping_an_unobserved_column_updates_its_sequence_and_dependent_coverage() {
    const SETUP: &str = "01_unproven_drop_setup.sql";
    const DROP: &str = "02_unproven_drop.sql";
    let before = replay(&[SETUP]);
    let source = before.relation("public", "inferred").unwrap();
    assert!(source.columns.is_empty());
    assert!(!source.coverage.columns.is_proven());
    assert!(source.coverage.triggers.is_proven());
    assert!(source.coverage.rls.is_proven());
    assert!(before
        .sequences
        .contains_key(&("public".into(), "discarded_owner".into())));

    let after = replay(&[SETUP, DROP]);
    let source = after.relation("public", "inferred").unwrap();
    for coverage in [
        &source.coverage.constraints,
        &source.coverage.indexes,
        &source.coverage.triggers,
        &source.coverage.rls,
    ] {
        assert!(
            matches!(coverage, CategoryCoverage::Unknown { file, line: 1, .. } if file == DROP)
        );
    }
    assert!(!after
        .sequences
        .contains_key(&("public".into(), "discarded_owner".into())));
    assert!(after
        .sequences
        .contains_key(&("public".into(), "retained_owner".into())));
    let without_cascade = ("public".into(), "dropped_without_cascade".into());
    assert!(before.sequences.contains_key(&without_cascade));
    assert!(!after.sequences.contains_key(&without_cascade));
    assert!(after
        .sequences
        .contains_key(&("public".into(), "retained_after_only".into())));
    let unrelated = after.relation("public", "unrelated_guard").unwrap();
    assert!(unrelated.coverage.all_proven());
    assert!(unrelated.policies.contains_key("independent_policy"));
}

#[test]
fn partition_indexes_preserve_postgresql_trim_and_substring_names() {
    let state = replay(&["03_trim_and_substring.sql"]);
    let child = state.relation("public", "text_child").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(child.indexes.len(), 7);
    for (child_name, parent_name) in [
        ("text_child_btrim_idx", "default_trim"),
        ("text_child_btrim_idx1", "explicit_trim"),
        ("text_child_ltrim_idx", "leading_trim"),
        ("text_child_rtrim_idx", "trailing_trim"),
        ("text_child_substr_idx", "substr_shorthand"),
        ("text_child_substring_idx", "substring_source"),
        ("text_child_substring_idx1", "substring_call"),
    ] {
        let index = child
            .indexes
            .get(child_name)
            .unwrap_or_else(|| panic!("missing {child_name}: {:?}", child.indexes.keys()));
        assert_eq!(
            index.partition_of,
            Some(("public".into(), "text_root".into(), parent_name.into()))
        );
    }
}

#[test]
fn using_index_withholds_constraint_proof_after_conditional_index_rename() {
    const SETUP: &str = "04_conditional_index_rename.sql";
    const PROMOTE: &str = "05_promote_index.sql";
    let before = replay(&[SETUP]);
    let table = before.relation("public", "promotion").unwrap();
    assert!(table.indexes.contains_key("candidate_index"));
    assert!(table.coverage.constraints.is_proven());
    assert!(!table.coverage.indexes.is_proven());

    let after = replay(&[SETUP, PROMOTE]);
    let table = after.relation("public", "promotion").unwrap();
    assert!(matches!(
        table.coverage.constraints,
        CategoryCoverage::Unknown { ref file, line: 1, .. } if file == PROMOTE
    ));
    assert!(table.coverage.columns.is_proven());
    assert!(table.unique_constraints.is_empty());
}

#[test]
fn inline_no_inherit_not_null_keeps_an_existing_child_column_nonnull() {
    const INLINE: &str = "06_inline_not_null_no_inherit.sql";
    let state = replay(&[INLINE]);
    for (table, nullable) in [
        ("not_null_parent", false),
        ("not_null_existing", false),
        ("not_null_existing_leaf", false),
        ("nullability_merged", true),
        ("later_direct", true),
        ("later_descendant", true),
        ("inline_only_parent", false),
        ("later_only", true),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.columns.is_proven(), "{table}");
        let column = |name| {
            relation
                .columns
                .iter()
                .find(|column| column.name == name)
                .unwrap_or_else(|| panic!("missing {table}.{name}"))
        };
        assert_eq!(column("inline_value").nullable, nullable, "{table}");
        assert!(!column("inherited_value").nullable, "{table}");
    }

    let dropped = replay(&[INLINE, "08_drop_inline_not_null.sql"]);
    for (table, nullable) in [("not_null_parent", true), ("not_null_existing", false)] {
        let relation = dropped.relation("public", table).unwrap();
        assert!(relation.coverage.columns.is_proven(), "{table}");
        let column = relation
            .columns
            .iter()
            .find(|column| column.name == "inline_value")
            .unwrap();
        assert_eq!(column.nullable, nullable, "{table}");
    }

    let continued = replay(&[INLINE, "07_named_not_null_no_inherit.sql"]);
    let existing = continued.relation("public", "not_null_existing").unwrap();
    assert!(!existing.coverage.columns.is_proven());
    let named = existing
        .columns
        .iter()
        .find(|column| column.name == "named_value")
        .unwrap();
    assert!(named.nullable);
    let later = continued.relation("public", "not_null_later").unwrap();
    assert!(!later.coverage.columns.is_proven());
}
