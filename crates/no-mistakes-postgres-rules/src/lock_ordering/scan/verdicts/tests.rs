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
    EmbeddedSqlCall, EmbeddedSqlKind, SchemaCatalog, SqlBranchJudgment, SqlResidualReason,
    SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_postgres_sql::LockingSelectMetadata;

fn lock(table: &str) -> LockingSelectMetadata {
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
        in_write: false,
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

fn abstains(judgment: SqlBranchJudgment, reason: SqlResidualReason) {
    assert_eq!(judgment.status, SqlVerdictStatus::Abstain);
    assert_eq!(judgment.reason, Some(reason));
}

#[test]
fn unresolved_sql_has_no_lock_metadata() {
    let error = super::metadata(&call(None), None).unwrap_err();
    assert_eq!(error, SqlResidualReason::UnresolvedSqlFragment);
}

#[test]
fn a_parsed_statement_without_variant_locations_has_no_prepared_facts() {
    let statement = SqlStatementFileFacts::default();
    let error =
        super::metadata(&call(Some(fixture_input!("items.sql"))), Some(&statement)).unwrap_err();
    assert_eq!(error, SqlResidualReason::MissingPreparedSqlFacts);
}

#[test]
fn textless_sql_without_a_lock_clause_abstains() {
    abstains(
        super::judge("row-lock-order", false, &call(None), None, None),
        SqlResidualReason::UnresolvedSqlFragment,
    );
}

#[test]
fn catalog_key_order_abstains_without_a_catalog() {
    let locks = vec![lock("items")];
    let metadata = Some(Ok(Cow::Owned(locks)));
    abstains(
        super::judge(
            "catalog-key-order",
            false,
            &call(Some(fixture_input!("items.sql"))),
            None,
            metadata.as_ref(),
        ),
        SqlResidualReason::MissingRelationCatalog,
    );
}

#[test]
fn an_interpolated_relation_that_is_in_the_catalog_is_still_unknown() {
    let catalog = SchemaCatalog::from_json(fixture_input!("placeholder.json")).unwrap();
    let locks = vec![lock("sql_placeholder_1")];
    let metadata = Some(Ok(Cow::Owned(locks)));
    abstains(
        super::judge(
            "catalog-key-order",
            false,
            &call(Some(fixture_input!("placeholder.sql"))),
            Some(&catalog),
            metadata.as_ref(),
        ),
        SqlResidualReason::UnknownLockedRelation,
    );
}
