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

#[test]
fn like_gates_index_comments_and_reattachment_preserves_existing_comments() {
    const FILE: &str = "03_index_comments.sql";
    let state = replay(FILE);
    for (name, include_comments) in [
        ("without_comments", false),
        ("with_comments", true),
        ("excluding_comments", false),
    ] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.all_proven(), "{name}");
        for (suffix, comment) in [
            ("_payload_idx", "ordinary index comment"),
            ("_pkey", "primary index comment"),
        ] {
            let index = &relation.indexes[&format!("{name}{suffix}")];
            assert_eq!(
                index.comment.as_deref(),
                include_comments.then_some(comment)
            );
            assert_eq!(
                index
                    .comment_provenance
                    .as_ref()
                    .map(|at| (at.file.as_str(), at.line)),
                include_comments.then_some((FILE, 7))
            );
        }
    }
    for (table, name, comment) in [
        ("fresh_partition", "fresh_partition_id_idx", None),
        ("attached_partition", "attached_partition_id_idx", None),
        (
            "existing_partition",
            "existing_index",
            Some("existing index comment"),
        ),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.all_proven(), "{table}");
        let index = &relation.indexes[name];
        assert_eq!(index.comment.as_deref(), comment);
        assert_eq!(index.comment_provenance.is_some(), comment.is_some());
    }
}
