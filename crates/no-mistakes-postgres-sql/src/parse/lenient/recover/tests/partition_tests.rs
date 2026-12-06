use super::{partition_label, tokens};

#[test]
fn recovers_only_structurally_valid_partition_bounds() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-bounded-statements")
            .join("sql/temporary-partition-bound-controls.sql"),
    )
    .unwrap();
    let statements = crate::parse::parse_postgres_sql_lenient(&sql);
    assert_eq!(
        statements.iter().map(partition_label).collect::<Vec<_>>(),
        ["AttachOf"; 6]
    );
    for statement in &statements[2..4] {
        let sqlparser::ast::Statement::AlterTable(table) = statement else {
            panic!("expected ALTER TABLE, got {statement}");
        };
        assert!(matches!(
            table.operations.as_slice(),
            [sqlparser::ast::AlterTableOperation::AttachPartitionOf {
                for_values: sqlparser::ast::ForValues::With {
                    modulus: 4,
                    remainder: 0
                },
                ..
            }]
        ));
    }
}

#[test]
fn generic_partition_fallback_requires_a_name_and_complete_bounds() {
    let fixture = crate::test_support::rule_fixture_root("postgres-bounded-statements").join("sql");
    for (file, controls) in [
        (
            "temporary-partition-bound-controls.sql",
            &[
                ("FROM (MINVALUE) TO (MAXVALUE)", true),
                ("IN (CAST(1 AS integer), 2)", true),
                ("IN (MINVALUE)", false),
                ("FROM (0) TO (10, 20)", false),
            ][..],
        ),
        (
            "temporary-partition-parse-controls.sql",
            &[
                ("CONCURRENTLY FINALIZE", false),
                ("orders, RENAME TO", false),
            ][..],
        ),
    ] {
        let sql = std::fs::read_to_string(fixture.join(file)).unwrap();
        for (control, accepted) in controls {
            let statement = sql.lines().find(|line| line.contains(control)).unwrap();
            let chunk = tokens(statement.trim_end_matches(';'));
            let recovered = super::super::partition::recover_partition_change(&chunk, None, true);
            if *accepted {
                assert!(recovered.is_some_and(|(_, named)| named), "{statement}");
            } else {
                assert!(recovered.is_none(), "{statement}");
            }
        }
    }
    let invalid_child = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/partition-attach-invalid-child.sql"
    ));
    let chunk = tokens(invalid_child.trim().trim_end_matches(';'));
    assert!(super::super::partition::recover_partition_change(&chunk, None, true).is_none());
}
