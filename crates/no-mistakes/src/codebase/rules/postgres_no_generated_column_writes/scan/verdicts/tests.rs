use super::super::history::Catalogs;
use super::judge;
use crate::codebase::postgres::{
    GeneratedTable, GeneratedTableColumns, SqlBranchJudgment, SqlStatementFileFacts,
    SqlVerdictStatus, SqlWriteColumns, SqlWriteFact,
};
use std::collections::BTreeMap;

fn catalogs(order: Option<Vec<String>>, complete: bool) -> Catalogs {
    let mut columns = GeneratedTableColumns::default();
    columns.insert_table(GeneratedTable {
        name: "votes".to_string(),
        generated: ["created_at".to_string()].into_iter().collect(),
        column_order: order,
    });
    let mut known_tables = BTreeMap::new();
    if complete {
        known_tables.insert("votes".to_string(), true);
    }
    Catalogs {
        catalog: columns.clone(),
        trigger: GeneratedTableColumns::default(),
        combined: columns,
        known_tables,
        uncertain_tables: Default::default(),
        known_visible: Default::default(),
        search_path: None,
    }
}

fn judgment(order: Option<Vec<String>>, complete: bool, width: Option<usize>) -> SqlBranchJudgment {
    let catalogs = catalogs(order, complete);
    let mut statement = SqlStatementFileFacts::default();
    statement.writes.push(SqlWriteFact {
        table: "votes".to_string(),
        columns: SqlWriteColumns::Positional(width),
        line: 1,
        column: 1,
        column_keys: None,
        self_assignment_only: false,
        default_values: false,
    });
    judge("generated-write", &statement, &|_, _| &catalogs)
}

#[test]
fn unknown_order_or_absent_width_abstains_and_known_zero_clears() {
    let order = Some(vec!["id".to_string(), "created_at".to_string()]);
    for complete in [true, false] {
        let absent = judgment(None, complete, None);
        assert_eq!(absent.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(absent.reason, Some("unknown-relation-or-write-width"));
        let zero = judgment(None, complete, Some(0));
        assert_eq!(zero.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(zero.reason, Some("unknown-relation-or-write-width"));
        let known_zero = judgment(order.clone(), complete, Some(0));
        assert_eq!(
            known_zero.status,
            SqlVerdictStatus::ProvenClear,
            "{complete}"
        );
        assert_eq!(known_zero.reason, None);
        let counted = judgment(None, complete, Some(2));
        assert_eq!(counted.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(counted.reason, Some("unknown-relation-or-write-width"));
        let defaults = judgment(order.clone(), complete, None);
        assert_eq!(defaults.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(defaults.reason, Some("unknown-relation-or-write-width"));
    }
    let hit = judgment(order, true, Some(2));
    assert_eq!(hit.status, SqlVerdictStatus::Violation);
    assert!(hit.survives_unknown);
    let covered = judgment(
        Some(vec!["id".to_string(), "created_at".to_string()]),
        true,
        Some(usize::MAX),
    );
    assert_eq!(covered.status, SqlVerdictStatus::Violation);
}

#[test]
fn named_write_uses_the_column_key_or_folded_name() {
    let mut statement = SqlStatementFileFacts::default();
    statement.writes.push(SqlWriteFact {
        table: "votes".to_string(),
        columns: SqlWriteColumns::Named(vec!["label".to_string()]),
        line: 1,
        column: 1,
        column_keys: Some(vec!["created_at".to_string()]),
        self_assignment_only: false,
        default_values: false,
    });
    let complete = catalogs(Some(vec!["id".to_string(), "created_at".to_string()]), true);
    let hit = judge("generated-write", &statement, &|_, _| &complete);
    assert_eq!(hit.status, SqlVerdictStatus::Violation);
    statement.writes[0].column_keys = Some(vec!["id".to_string()]);
    let clear = judge("generated-write", &statement, &|_, _| &complete);
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);
    let incomplete = catalogs(
        Some(vec!["id".to_string(), "created_at".to_string()]),
        false,
    );
    let unknown = judge("generated-write", &statement, &|_, _| &incomplete);
    assert_eq!(unknown.status, SqlVerdictStatus::Abstain);
    assert_eq!(unknown.reason, Some("unknown-relation-or-write-width"));
    statement.writes[0].column_keys = None;
    statement.writes[0].columns = SqlWriteColumns::Named(vec!["Created_At".to_string()]);
    let folded = judge("generated-write", &statement, &|_, _| &complete);
    assert_eq!(folded.status, SqlVerdictStatus::Violation);
    statement.writes[0].columns = SqlWriteColumns::Named(vec!["Note".to_string()]);
    let other = judge("generated-write", &statement, &|_, _| &complete);
    assert_eq!(other.status, SqlVerdictStatus::ProvenClear);
}

#[test]
fn declared_schema_resolves_named_write_width_after_migration_recreates_table() {
    use crate::codebase::postgres::{
        extract_migration_facts, extract_sql_statement_facts, SchemaCatalog,
    };
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let snapshot = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let mut migration = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace/migration.sql"
    )));
    migration.path = root.join("migration.sql");
    let schema = [&migration];
    let baseline = catalog::before_migrations(&snapshot, &schema).unwrap();
    let options = compile_options(&Options::default()).unwrap();
    let tables = catalog::tables_before(&schema, &migration.path, 2, 1, &baseline);
    let catalogs = Catalogs::build(&tables, &options);
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace/migration.sql"
    ));
    let statement = extract_sql_statement_facts(source.lines().nth(1).unwrap());
    assert_eq!(statement.writes.len(), 1);
    let verdict = judge("generated-write", &statement, &|_, _| &catalogs);
    assert_eq!(verdict.status, SqlVerdictStatus::ProvenClear);
}
