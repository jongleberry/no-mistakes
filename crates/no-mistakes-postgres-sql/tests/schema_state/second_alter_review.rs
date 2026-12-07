use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaIdentityKind as Identity;

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-review-second"), &[file]);
    SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)])
}

#[test]
fn attaches_equivalent_indexes_with_postgresql_constraint_eligibility() {
    let state = replay("1_index_attachment.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    for (table, index, parent, parent_index, indexes) in [
        (
            "primary_child",
            "primary_child_pkey",
            "plain_parent",
            "plain_parent_idx",
            1,
        ),
        (
            "unbacked_child",
            "unbacked_child_pkey",
            "keyed_parent",
            "keyed_parent_pkey",
            2,
        ),
        (
            "unique_child",
            "unique_child_pkey",
            "distinct_parent",
            "distinct_parent_pkey",
            2,
        ),
        (
            "deferrable_child",
            "deferrable_child_id_key",
            "immediate_parent",
            "immediate_parent_id_key",
            1,
        ),
        (
            "predicate_child",
            "predicate_existing",
            "predicate_parent",
            "predicate_root",
            1,
        ),
        (
            "explicit_child",
            "explicit_child_pkey",
            "explicit_parent",
            "explicit_parent_idx",
            1,
        ),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.indexes.is_proven(), "{table}");
        assert_eq!(relation.indexes.len(), indexes, "{table}");
        assert_eq!(
            relation.indexes[index].partition_of,
            Some(("public".into(), parent.into(), parent_index.into())),
            "{table}"
        );
    }
    let relation = state.relation("public", "deferrable_child").unwrap();
    assert!(!relation.indexes["deferrable_child_id_key"].immediate);
}

#[test]
fn preserves_constraint_and_identity_properties_through_ddl() {
    let state = replay("2_constraints_and_identity.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let relation = |name| state.relation("public", name).unwrap();
    assert!(!relation("promoted").indexes["promoted_idx"].immediate);
    for name in ["check_added", "check_inline", "check_grandchild"] {
        let table = relation(name);
        let check = &table.check_constraints["positive"];
        assert!(table.coverage.constraints.is_proven(), "{name}");
        assert_eq!(check.inheritance_count, 1, "{name}");
        assert_eq!(check.local, name != "check_grandchild", "{name}");
    }
    assert!(!relation("checks_source").check_constraints["positive"].validated);
    assert!(relation("checks_copy").check_constraints["positive"].validated);
    for name in ["identity_parent", "identity_middle", "identity_leaf"] {
        assert_eq!(
            relation(name).columns[0].identity,
            Some(Identity::Always),
            "{name}"
        );
    }
    assert_eq!(
        relation("ordinary_identity_parent").columns[0].identity,
        Some(Identity::ByDefault)
    );
    assert_eq!(
        relation("ordinary_identity_child").columns[0].identity,
        None
    );
}
