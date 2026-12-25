use super::super::history::Catalogs;
use super::judge;
use no_mistakes_postgres_engine::{
    SqlBranchJudgment, SqlStatementFileFacts, SqlVerdictStatus, SqlWriteColumns, SqlWriteFact,
};
use no_mistakes_postgres_sql::dml::{GeneratedTable, GeneratedTableColumns};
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
        base: std::sync::Arc::new(super::super::history::catalogs::CatalogBase {
            catalog: columns.clone(),
            combined: columns,
            known_tables,
            ..Default::default()
        }),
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
        positional_defaults: Vec::new(),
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
        assert_eq!(
            absent.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
        );
        let zero = judgment(None, complete, Some(0));
        assert_eq!(zero.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(
            zero.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
        );
        let known_zero = judgment(order.clone(), complete, Some(0));
        assert_eq!(
            known_zero.status,
            SqlVerdictStatus::ProvenClear,
            "{complete}"
        );
        assert_eq!(known_zero.reason, None);
        let counted = judgment(None, complete, Some(2));
        assert_eq!(counted.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(
            counted.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
        );
        let defaults = judgment(order.clone(), complete, None);
        assert_eq!(defaults.status, SqlVerdictStatus::Abstain, "{complete}");
        assert_eq!(
            defaults.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
        );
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
        positional_defaults: Vec::new(),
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
    assert_eq!(
        unknown.reason,
        Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
    );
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
    use crate::no_generated_column_writes::catalog;
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog};
    use no_mistakes_postgres_sql::extract_migration_facts;
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace",
    );

    let snapshot =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let mut migration = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace/migration.sql"
    )));
    migration.path = root.join("migration.sql");
    let schema = [&migration];
    let baseline = catalog::before_migrations(&snapshot, &schema).unwrap();
    let options = crate::no_generated_column_writes::Policy::default();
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

#[test]
fn positional_defaults_and_guarded_drops_preserve_policy_specific_verdicts() {
    use super::super::{extend_writes, positional, Policy};
    use crate::no_generated_column_writes::catalog;
    use no_mistakes_postgres_engine::extract_sql_statement_facts;
    use no_mistakes_postgres_sql::types::SqlCreationNamespace;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/replay-default-drop/replay.sql"
    ));
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let tables = catalog::live_tables(&[&file], &Default::default());
    let policy = Policy::new(&[], &["touched_at".into()]).unwrap();
    let mut snapshot = Catalogs::build(&tables, &policy);
    for (line, generated, trigger) in [
        (2, false, false),
        (3, false, false),
        (4, true, false),
        (5, false, true),
        (6, true, true),
        (12, true, false),
        (14, true, false),
        (21, true, false),
        (22, false, false),
    ] {
        let stmt = extract_sql_statement_facts(sql.lines().nth(line - 1).unwrap());
        let guarded = matches!(line, 12 | 14);
        snapshot.search_path =
            guarded.then(|| SqlCreationNamespace::Ordered(vec!["a".into(), "b".into()]));
        for (check, hit) in [("generated-write", generated), ("trigger-write", trigger)] {
            let status = judge(check, &stmt, &|_, _| &snapshot).status;
            assert_eq!(
                status,
                if hit {
                    SqlVerdictStatus::Violation
                } else if guarded {
                    SqlVerdictStatus::Abstain
                } else {
                    SqlVerdictStatus::ProvenClear
                },
                "line {line} {check}"
            );
        }
        let mut messages = Vec::new();
        extend_writes(
            "replay.sql",
            &[stmt],
            &mut |_, _, _, f| messages.push(f.message),
            &|_, _| &snapshot,
            &positional::WriteScan {
                source: None,
                anchors: &[],
                uncertainty: &positional::PositionalUncertainty::Report,
            },
        );
        assert_eq!(
            messages.len(),
            usize::from(generated) + usize::from(trigger) + usize::from(guarded),
            "{line} {messages:?}"
        );
    }
}

#[test]
fn only_optional_table_lookup_can_leave_the_column_order_unknown() {
    use crate::no_generated_column_writes::{catalog, Policy};
    use no_mistakes_postgres_engine::extract_sql_statement_facts;
    use no_mistakes_postgres_sql::types::SqlCreationNamespace;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/replay-drop-order/replay.sql"
    ));
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let tables = catalog::live_tables(&[&file], &Default::default());
    let mut snapshot = Catalogs::build(&tables, &Policy::default());
    snapshot.search_path = Some(SqlCreationNamespace::Ordered(vec!["a".into(), "b".into()]));
    for (line, expected) in [
        (6, SqlVerdictStatus::Abstain),
        (8, SqlVerdictStatus::ProvenClear),
        (10, SqlVerdictStatus::ProvenClear),
        (16, SqlVerdictStatus::ProvenClear),
        (17, SqlVerdictStatus::Violation),
    ] {
        let statement = extract_sql_statement_facts(sql.lines().nth(line - 1).unwrap());
        assert_eq!(
            judge("generated-write", &statement, &|_, _| &snapshot).status,
            expected,
            "line {line}"
        );
        assert!(!snapshot.uncertain_write_target(&snapshot.combined, &statement.writes[0]));
    }
}

#[test]
fn qualified_missing_schema_does_not_inherit_unqualified_generated_columns() {
    use super::super::{extend_writes, positional};
    use no_mistakes_postgres_engine::extract_sql_statement_facts;
    let mut columns = GeneratedTableColumns::default();
    columns.insert_table(GeneratedTable {
        name: "items".to_string(),
        generated: ["created_at".to_string()].into_iter().collect(),
        column_order: Some(vec![
            "id".to_string(),
            "created_at".to_string(),
            "note".to_string(),
        ]),
    });
    let mut known_tables = BTreeMap::new();
    known_tables.insert("items".to_string(), true);
    let snapshot = Catalogs {
        base: std::sync::Arc::new(super::super::history::catalogs::CatalogBase {
            catalog: columns.clone(),
            combined: columns,
            known_tables,
            ..Default::default()
        }),
        search_path: None,
    };
    let missing = extract_sql_statement_facts("UPDATE missing.items SET created_at = now()");
    let mut findings = Vec::new();
    extend_writes(
        "input.rs",
        std::slice::from_ref(&missing),
        &mut |_, _, _, f| findings.push(f),
        &|_, _| &snapshot,
        &positional::WriteScan {
            source: None,
            anchors: &[],
            uncertainty: &positional::PositionalUncertainty::Report,
        },
    );
    assert!(findings.is_empty(), "{findings:?}");
    let verdict = judge("generated-write", &missing, &|_, _| &snapshot);
    assert_eq!(verdict.status, SqlVerdictStatus::Abstain);
    assert_eq!(
        verdict.reason,
        Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
    );

    let bare_hit = extract_sql_statement_facts("UPDATE items SET created_at = now()");
    assert_eq!(
        judge("generated-write", &bare_hit, &|_, _| &snapshot).status,
        SqlVerdictStatus::Violation
    );
    let bare_clear = extract_sql_statement_facts("UPDATE items SET note = $1");
    assert_eq!(
        judge("generated-write", &bare_clear, &|_, _| &snapshot).status,
        SqlVerdictStatus::ProvenClear
    );
}

#[test]
fn qualified_writes_to_unqualified_ddl_tables_follow_unanalyzable_policy() {
    use super::super::{extend_writes, positional};
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, EmbeddedSqlOptions};

    let mut columns = GeneratedTableColumns::default();
    columns.insert_table(GeneratedTable {
        name: "items".to_string(),
        generated: ["created_at".to_string()].into_iter().collect(),
        column_order: Some(vec![
            "id".to_string(),
            "created_at".to_string(),
            "note".to_string(),
        ]),
    });
    columns.insert_table(GeneratedTable {
        name: "\"audit.log\"".to_string(),
        generated: ["created_at".to_string()].into_iter().collect(),
        column_order: None,
    });
    let mut known_tables = BTreeMap::new();
    known_tables.insert("items".to_string(), true);
    known_tables.insert("\"audit.log\"".to_string(), true);
    let ambient = Catalogs {
        base: std::sync::Arc::new(super::super::history::catalogs::CatalogBase {
            catalog: columns.clone(),
            combined: columns.clone(),
            known_tables: known_tables.clone(),
            ambient_tables: ["items".to_string(), "\"audit.log\"".to_string()]
                .into_iter()
                .collect(),
            ..Default::default()
        }),
        search_path: None,
    };
    let run = |sql: &str, snapshot: &Catalogs, uncertainty: &positional::PositionalUncertainty| {
        let statement = extract_sql_statement_facts(sql);
        let mut findings = Vec::new();
        extend_writes(
            "writes.sql",
            std::slice::from_ref(&statement),
            &mut |_, _, _, f| findings.push(f),
            &|_, _| snapshot,
            &positional::WriteScan {
                source: Some(sql),
                anchors: &[],
                uncertainty,
            },
        );
        findings
    };

    for sql in [
        "UPDATE public.items SET created_at = now()",
        "UPDATE missing.items SET created_at = now()",
        "UPDATE public.\"audit.log\" SET created_at = now()",
    ] {
        let reported = run(sql, &ambient, &positional::PositionalUncertainty::Report);
        assert_eq!(reported.len(), 1, "{sql}: {reported:?}");
        assert_eq!(reported[0].target.as_deref(), Some("unanalyzable"));
        assert!(reported[0]
            .message
            .contains("unqualified table definition whose schema is unresolved"));

        let advisories = std::cell::RefCell::new(Vec::new());
        let profile = EmbeddedSqlOptions::default();
        let advised = run(
            sql,
            &ambient,
            &positional::PositionalUncertainty::Advise(
                &|verdict| advisories.borrow_mut().push(verdict),
                &profile,
            ),
        );
        assert!(advised.is_empty(), "{sql}: {advised:?}");
        let verdicts = advisories.borrow();
        assert_eq!(verdicts.len(), 1, "{sql}");
        assert_eq!(verdicts[0].status, SqlVerdictStatus::Abstain);
        assert_eq!(verdicts[0].subcheck, "generated-write");
        assert!(verdicts[0].advisory);

        assert!(run(sql, &ambient, &positional::PositionalUncertainty::Ignore).is_empty());

        let stmt = extract_sql_statement_facts(sql);
        let verdict = judge("generated-write", &stmt, &|_, _| &ambient);
        assert_eq!(verdict.status, SqlVerdictStatus::Abstain);
        assert_eq!(
            verdict.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOrWriteWidth)
        );
    }

    for sql in [
        "UPDATE public.items SET note = $1",
        "UPDATE pg_temp.items SET created_at = now()",
        "UPDATE pg_temp_2.items SET created_at = now()",
    ] {
        assert!(
            run(sql, &ambient, &positional::PositionalUncertainty::Report).is_empty(),
            "{sql}"
        );
    }

    let with_view = Catalogs {
        base: std::sync::Arc::new(super::super::history::catalogs::CatalogBase {
            catalog: columns.clone(),
            combined: columns,
            known_tables,
            occupied_views: ["public.items".to_string()].into_iter().collect(),
            ambient_tables: ["items".to_string()].into_iter().collect(),
            ..Default::default()
        }),
        search_path: None,
    };
    assert!(run(
        "UPDATE public.items SET created_at = now()",
        &with_view,
        &positional::PositionalUncertainty::Report,
    )
    .is_empty());
}
