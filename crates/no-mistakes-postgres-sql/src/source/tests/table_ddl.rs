use super::super::{PostgresSqlAlterOperation as Operation, PostgresSqlStatementKind as Kind};
use super::{facts, fixture};

#[test]
fn mixed_alter_rejects_incomplete_temporal_constraints() {
    let parsed = facts("table-ddl-review.sql");
    assert_eq!(parsed.diagnostics.len(), 2, "{parsed:?}");
    assert!(parsed
        .diagnostics
        .iter()
        .all(|d| d.message.contains("OVERLAPS")));
    assert_eq!(parsed.statements.len(), 1);
    assert!(matches!(parsed.statements[0].facts, Kind::Select { .. }));
}

#[test]
fn selective_delete_spans_and_index_parameter_identity_preserve_source_distinctions() {
    let file = "table-ddl-review-clean.sql";
    let sql = fixture(file);
    let parsed = facts(file);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Kind::CreateTable { constraints, .. } = &parsed.statements[0].facts else {
        panic!("expected CREATE TABLE")
    };
    let span = constraints[0].span.as_ref().unwrap();
    assert_eq!(
        &sql[span.start.offset..span.end.offset],
        "FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET NULL (a)"
    );
    let Kind::AlterTable { operations, .. } = &parsed.statements[1].facts else {
        panic!("expected ALTER TABLE")
    };
    let Operation::AddConstraint { constraint, .. } = &operations[0] else {
        panic!("expected ADD FOREIGN KEY")
    };
    let span = constraint.span.as_ref().unwrap();
    assert_eq!(
        &sql[span.start.offset..span.end.offset],
        "FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET DEFAULT /* action */ (a)"
    );
    let identity = |position: usize| {
        let Kind::CreateIndex { index } = &parsed.statements[position].facts else {
            panic!("expected CREATE INDEX")
        };
        &index.structural_identity
    };
    assert_eq!(identity(3), identity(4));
    assert_ne!(identity(3), identity(5));
    assert_ne!(identity(6), identity(7));
}

#[test]
fn table_ddl_preserves_typed_operations_and_index_facts() {
    let parsed = facts("table-ddl-clean.sql");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.statements.len(), 91);
    let Kind::AlterTable { operations, .. } = &parsed.statements[0].facts else {
        panic!("expected ALTER TABLE")
    };
    assert!(matches!(&operations[..], [
        Operation::Other { sql },
        Operation::AddColumn { column },
        Operation::SetDefault { .. }
    ] if sql == "ALTER COLUMN a SET STATISTICS 100" && !column.nullable));
    assert!(
        matches!(&parsed.statements[2].facts, Kind::CreateTable { columns, .. } if !columns[0].nullable)
    );
    assert!(matches!(&parsed.statements[16].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(), [Operation::AlterColumnType { using: Some(_), .. }])));
    assert!(matches!(&parsed.statements[50].facts,
        Kind::CreateIndex { index } if index.unique && index.predicate.is_some() && !index.nulls_distinct));
    assert!(matches!(&parsed.statements[60].facts,
        Kind::Drop { drop } if drop.object_type == "INDEX" && drop.if_exists && drop.restrict && drop.names[0].sql == "i"));
    assert!(
        matches!(&parsed.statements[70].facts, Kind::CreateTable { constraints, .. }
        if constraints[0].columns.len() == 2 && constraints[0].referenced_columns.len() == 2)
    );
    assert!(matches!(&parsed.statements[78].facts,
        Kind::AlterTable { operations, .. } if matches!(operations.as_slice(),
            [Operation::AddConstraint { constraint, .. }] if constraint.on_delete.as_deref() == Some("SET NULL"))));
    let [Kind::CreateIndex { index: first }, Kind::CreateIndex { index: second }] =
        [&parsed.statements[87].facts, &parsed.statements[88].facts]
    else {
        panic!("expected parameterized operator classes")
    };
    assert_ne!(first.structural_identity, second.structural_identity);
    let class = first.keys[0].operator_class.as_ref().unwrap();
    assert_eq!(class.parts[0].identity, "gist_trgm_ops");
    assert!(!first.keys[0].ascending && !first.keys[0].nulls_first);
}

#[test]
fn incomplete_ddl_diagnoses_and_recovers_at_the_next_statement() {
    let parsed = facts("table-ddl.sql");
    assert_eq!(
        parsed.diagnostics.len(),
        20,
        "{:?} {:?}",
        parsed.statements,
        parsed.diagnostics
    );
    assert_eq!(parsed.statements.len(), 1);
    assert!(matches!(parsed.statements[0].facts, Kind::Select { .. }));
}
