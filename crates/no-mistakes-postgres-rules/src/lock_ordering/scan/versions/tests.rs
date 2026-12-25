use super::prepared_findings;
use crate::lock_ordering::{compile_options, Options, UNPARSEABLE_TARGET};
use no_mistakes_postgres_engine::statements::SqlVariantLocations;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlStatementFileFacts};
use no_mistakes_postgres_sql::LockingSelectMetadata;

#[test]
fn poisoned_member_for_update_variant_reports_unparseable_only_without_directive_or_lock() {
    let opts = compile_options(&Options::default()).unwrap();
    let call = EmbeddedSqlCall {
        line: 9,
        sql_text: Some("SELECT id FROM accounts WHERE id = 1 FOR UPDATE".to_string()),
        poisoned_member: true,
        ..Default::default()
    };
    let empty_stmt = SqlStatementFileFacts {
        variant_locations: Some(SqlVariantLocations::default()),
        ..Default::default()
    };

    let mut unparseable = false;
    let mut emitted = Vec::new();
    prepared_findings(
        "src/q.ts",
        (&call, false),
        &empty_stmt,
        &opts,
        None,
        |_, finding| emitted.push(finding),
        &mut unparseable,
    );
    assert!(unparseable);
    assert_eq!(emitted.len(), 1);
    assert_eq!(emitted[0].target.as_deref(), Some(UNPARSEABLE_TARGET));

    let mut waived_unparseable = false;
    let mut waived_emitted = Vec::new();
    prepared_findings(
        "src/q.ts",
        (&call, true),
        &empty_stmt,
        &opts,
        None,
        |_, finding| waived_emitted.push(finding),
        &mut waived_unparseable,
    );
    assert!(!waived_unparseable);
    assert!(waived_emitted.is_empty());

    let locked_stmt = SqlStatementFileFacts {
        variant_locations: Some(SqlVariantLocations {
            locking: vec![LockingSelectMetadata {
                has_multi_row_predicate: true,
                has_order_by: false,
                skips_locked_rows: false,
                tables: Some(vec!["accounts".to_string()]),
                table_qualifiers: None,
                order: None,
                pinned_columns: None,
                join_equalities: Vec::new(),
                only_tables: Default::default(),
                in_write: false,
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut locked_unparseable = false;
    let mut locked_emitted = Vec::new();
    prepared_findings(
        "src/q.ts",
        (&call, false),
        &locked_stmt,
        &opts,
        None,
        |_, finding| locked_emitted.push(finding),
        &mut locked_unparseable,
    );
    assert!(!locked_unparseable);
    assert_eq!(locked_emitted.len(), 1);
    assert_eq!(locked_emitted[0].target.as_deref(), Some("lock-ordering"));
}
