use super::prepared_findings;
use crate::lock_ordering::{compile_options, Options, UNPARSEABLE_TARGET};
use no_mistakes_postgres_engine::statements::SqlVariantLocations;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlStatementFileFacts};
use no_mistakes_postgres_sql::LockingSelectMetadata;

#[test]
fn poisoned_member_for_update_variant_uses_dropped_parse_failure_flag() {
    let opts = compile_options(&Options::default()).unwrap();
    let call = EmbeddedSqlCall {
        line: 9,
        sql_text: Some("SELECT id FROM accounts WHERE id = 1 FOR UPDATE".to_string()),
        poisoned_member: true,
        poisoned_member_position: None,
        ..Default::default()
    };
    let dropped_stmt = SqlStatementFileFacts {
        opaque_prefix_parse_failed: true,
        variant_locations: Some(SqlVariantLocations::default()),
        ..Default::default()
    };

    let mut unparseable = false;
    let mut emitted = Vec::new();
    prepared_findings(
        "src/q.ts",
        (&call, false),
        &dropped_stmt,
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
        &dropped_stmt,
        &opts,
        None,
        |_, finding| waived_emitted.push(finding),
        &mut waived_unparseable,
    );
    assert!(!waived_unparseable);
    assert!(waived_emitted.is_empty());

    let locked_stmt = SqlStatementFileFacts {
        opaque_prefix_parse_failed: true,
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
    assert!(locked_unparseable);
    assert_eq!(locked_emitted.len(), 2);
    assert!(locked_emitted
        .iter()
        .any(|f| f.target.as_deref() == Some(UNPARSEABLE_TARGET)));
    assert!(locked_emitted
        .iter()
        .any(|f| f.target.as_deref() == Some("lock-ordering")));

    let clean_stmt = SqlStatementFileFacts {
        opaque_prefix_parse_failed: false,
        parse_failed: false,
        variant_locations: Some(SqlVariantLocations::default()),
        ..Default::default()
    };
    for sql in [
        "SELECT id FROM accounts WHERE note = 'waiting for update' AND id = sql_placeholder_1",
        "SELECT id FROM accounts /* waiting for update */ WHERE id = sql_placeholder_1",
    ] {
        let clean_call = EmbeddedSqlCall {
            line: 12,
            sql_text: Some(sql.to_string()),
            poisoned_member: true,
            poisoned_member_position: None,
            ..Default::default()
        };
        let mut clean_unparseable = false;
        let mut clean_emitted = Vec::new();
        prepared_findings(
            "src/q.ts",
            (&clean_call, false),
            &clean_stmt,
            &opts,
            None,
            |_, finding| clean_emitted.push(finding),
            &mut clean_unparseable,
        );
        assert!(!clean_unparseable, "{sql}");
        assert!(clean_emitted.is_empty(), "{sql}: {clean_emitted:?}");
    }
}
