use std::collections::BTreeSet;

use no_mistakes_postgres_engine::{
    SqlColumnClause, SqlColumnUseFact, SqlStatementFileFacts, SqlVerdictStatus,
};

#[test]
fn a_same_named_column_on_another_table_is_clear() {
    let tracked = [super::Tracked {
        table: "orders".to_string(),
        identity: "orders".to_string(),
        unique_owner: None,
        column: "total".to_string(),
        source: "id".to_string(),
        function: None,
    }];
    let mut columns = super::ColumnIndex::default();
    for table in ["orders", "invoices"] {
        columns.columns.insert(
            table.to_string(),
            BTreeSet::from(["id".to_string(), "total".to_string()]),
        );
    }
    let statement = SqlStatementFileFacts {
        mutation_column_uses: vec![SqlColumnUseFact {
            table: "invoices".to_string(),
            column: "total".to_string(),
            candidate_tables: None,
            clause: SqlColumnClause::Where,
            line: 3,
            position_column: 1,
        }],
        ..Default::default()
    };
    let judgment = super::judge("where", &statement, &tracked, &columns);
    assert_eq!(judgment.status, SqlVerdictStatus::ProvenClear);
    assert!(judgment.reason.is_none());
}
