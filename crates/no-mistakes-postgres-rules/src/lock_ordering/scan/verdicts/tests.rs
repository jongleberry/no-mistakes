macro_rules! fixture_input {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-lock-ordering/unit-fixture/",
            $name
        ))
    };
}
use std::borrow::Cow;

use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlKind, SchemaCatalog, SqlBranchJudgment, SqlStatementFileFacts,
    SqlVerdictStatus,
};
use no_mistakes_postgres_sql::LockingSelectMetadata;

fn lock(table: &str) -> LockingSelectMetadata {
    locking(table, false)
}

fn interpolated_lock(table: &str) -> LockingSelectMetadata {
    locking(table, true)
}

fn locking(table: &str, interpolated: bool) -> LockingSelectMetadata {
    LockingSelectMetadata {
        has_multi_row_predicate: true,
        has_order_by: false,
        skips_locked_rows: false,
        tables: Some(vec![table.to_string()]),
        table_qualifiers: None,
        order: None,
        pinned_columns: None,
        join_equalities: Vec::new(),
        only_tables: Default::default(),
        has_recovered_relation_placeholder: interpolated,
    }
}

fn call(sql_text: Option<&str>) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line: 1,
        kind: EmbeddedSqlKind::Inline,
        sql_text: sql_text.map(str::to_string),
        ..Default::default()
    }
}

fn abstains(judgment: SqlBranchJudgment, reason: &str) {
    assert_eq!(judgment.status, SqlVerdictStatus::Abstain);
    assert_eq!(judgment.reason, Some(reason));
}

#[test]
fn unresolved_sql_has_no_lock_metadata() {
    let error = super::metadata(&call(None), None).unwrap_err();
    assert_eq!(error, "unresolved-sql-fragment");
}

#[test]
fn a_parsed_statement_without_variant_locations_has_no_prepared_facts() {
    let statement = SqlStatementFileFacts::default();
    let error =
        super::metadata(&call(Some(fixture_input!("items.sql"))), Some(&statement)).unwrap_err();
    assert_eq!(error, "missing-prepared-sql-facts");
}

#[test]
fn textless_sql_without_a_lock_clause_abstains() {
    let metadata: Result<Cow<'_, [LockingSelectMetadata]>, &'static str> = Err("unused");
    abstains(
        super::judge("row-lock-order", false, &call(None), None, &metadata),
        "unresolved-sql-fragment",
    );
}

#[test]
fn catalog_key_order_abstains_without_a_catalog() {
    let locks = vec![lock("items")];
    let metadata = Ok(Cow::Owned(locks));
    abstains(
        super::judge(
            "catalog-key-order",
            false,
            &call(Some(fixture_input!("items.sql"))),
            None,
            &metadata,
        ),
        "missing-relation-catalog",
    );
}

#[test]
fn an_interpolated_relation_takes_precedence_over_catalog_membership() {
    let catalog = SchemaCatalog::from_json(fixture_input!("placeholder.json")).unwrap();
    let locks = vec![interpolated_lock("sql_placeholder_1")];
    let metadata = Ok(Cow::Owned(locks));
    abstains(
        super::judge(
            "catalog-key-order",
            false,
            &call(Some(fixture_input!("placeholder.sql"))),
            Some(&catalog),
            &metadata,
        ),
        "open-interpolated-relation",
    );
}

#[test]
fn an_open_interpolated_relation_abstains_before_row_order() {
    let mut positioned = call(Some(fixture_input!("placeholder.sql")));
    positioned.recovered_placeholder_positions.push((1, 15));
    let locks = vec![interpolated_lock("sql_placeholder_1")];
    let metadata = Ok(Cow::Owned(locks));
    abstains(
        super::judge("row-lock-order", false, &positioned, None, &metadata),
        "open-interpolated-relation",
    );
}

#[test]
fn user_authored_marker_spelling_is_not_an_open_interpolation() {
    let mut positioned = call(Some(fixture_input!("placeholder.sql")));
    positioned.recovered_placeholder_positions.push((1, 15));
    let locks = vec![lock("sql_placeholder_1")];
    let metadata = Ok(Cow::Owned(locks));
    assert_eq!(
        super::judge("row-lock-order", false, &positioned, None, &metadata).status,
        SqlVerdictStatus::Violation
    );
}
