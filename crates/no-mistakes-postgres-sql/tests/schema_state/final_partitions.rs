use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-final-partitions"), &[file]);
    SchemaState::from_named_files(&[(file, &loaded[0].1)])
}

#[test]
fn attaching_preserves_independent_child_not_null_constraints() {
    let state = replay("01_attach_nullability.sql");
    for (table, local_value_nullable) in [
        ("attach_root", true),
        ("attach_child", false),
        ("attach_leaf", false),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.all_proven(), "{table}");
        assert_eq!(relation.columns[1].name, "local_value");
        assert_eq!(
            relation.columns[1].nullable, local_value_nullable,
            "{table}"
        );
        assert_eq!(relation.columns[2].name, "inherited_value");
        assert!(relation.columns[2].nullable, "{table}");
    }
}

#[test]
fn attaches_hash_partitions_with_both_option_orders() {
    let state = replay("02_hash_bounds.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    for table in ["reverse_child", "native_child", "radix_child"] {
        let relation = state.relation("hash_ddl", table).unwrap();
        assert!(relation.coverage.all_proven(), "{table}");
        assert_eq!(
            relation.partition_of,
            Some(("hash_ddl".into(), "hash_root".into()))
        );
        let index = &relation.indexes[&format!("{table}_pkey")];
        assert_eq!(
            index.partition_of,
            Some((
                "hash_ddl".into(),
                "hash_root".into(),
                "hash_root_pkey".into()
            ))
        );
    }
}
