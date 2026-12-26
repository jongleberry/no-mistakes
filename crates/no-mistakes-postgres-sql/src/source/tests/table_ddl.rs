use super::super::{PostgresSqlAlterOperation as Operation, PostgresSqlStatementKind as Kind};
use super::facts;

#[test]
fn table_ddl_preserves_typed_operations_and_index_facts() {
    let parsed = facts("table-ddl-clean.sql");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.statements.len(), 87);
    let Kind::AlterTable { operations, .. } = &parsed.statements[0].facts else {
        panic!("expected ALTER TABLE")
    };
    assert!(matches!(&operations[..], [
        Operation::Other { sql },
        Operation::AddColumn { column },
        Operation::SetDefault { .. }
    ] if sql == "ALTER COLUMN a SET STATISTICS 100" && !column.nullable));
    assert!(matches!(&parsed.statements[2].facts, Kind::CreateTable { columns, .. } if !columns[0].nullable));
    assert!(matches!(&parsed.statements[16].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(), [Operation::AlterColumnType { using: Some(_), .. }])));
    assert!(matches!(&parsed.statements[50].facts,
        Kind::CreateIndex { index } if index.unique && index.predicate.is_some() && !index.nulls_distinct));
    assert!(matches!(&parsed.statements[60].facts,
        Kind::Drop { drop } if drop.object_type == "INDEX" && drop.if_exists && drop.restrict && drop.names[0].sql == "i"));
    assert!(matches!(&parsed.statements[70].facts, Kind::CreateTable { constraints, .. }
        if constraints[0].columns.len() == 2 && constraints[0].referenced_columns.len() == 2));
    assert!(matches!(&parsed.statements[78].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(),
            [Operation::AddConstraint { constraint, .. }] if constraint.on_delete.as_deref() == Some("SET NULL"))));
}

#[test]
fn incomplete_ddl_diagnoses_and_recovers_at_the_next_statement() {
    let parsed = facts("table-ddl.sql");
    assert_eq!(parsed.diagnostics.len(), 20, "{:?}", parsed.statements);
    assert_eq!(parsed.statements.len(), 1);
    assert!(matches!(parsed.statements[0].facts, Kind::Select { .. }));
}
