use super::*;

#[test]
fn combined_catalog_reports_both_column_kinds() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/both-column-kinds",
    );
    let paths = [root.join("schema.sql"), root.join("writes.sql")];
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    let schema =
        crate::codebase::postgres::extract_schema_facts(&root, &sources, &paths[..1]).unwrap();
    let tables =
        super::super::catalog::live_tables(&schema.iter().collect::<Vec<_>>(), &Default::default());
    let generated = super::super::catalog::catalog_from_tables(&tables, &[]);
    let trigger =
        super::super::catalog::trigger_catalog_from_tables(&tables, &["updated_at".into()]);
    let mut combined = trigger.clone();
    combined.extend_from(&generated);
    let catalogs = Catalogs {
        catalog: generated,
        trigger,
        combined,
        uncertain_tables: Default::default(),
        known_visible: Default::default(),
        search_path: None,
        known_tables: tables
            .iter()
            .map(|(name, table)| (name.clone(), table.is_complete()))
            .collect(),
    };
    let source = sources.read_path(&paths[1]).unwrap();
    let mut statement = crate::codebase::postgres::extract_sql_statement_facts(&source);
    let uncertainty = super::positional::PositionalUncertainty::Ignore;
    for contains_column_keys in [true, false] {
        if !contains_column_keys {
            for write in &mut statement.writes {
                write.column_keys = None;
            }
        }
        let mut findings = crate::codebase::rules::PostgresFindings::default();
        extend_writes(
            &mut findings,
            "writes.sql",
            std::slice::from_ref(&statement),
            &mut crate::codebase::rules::VariantFindingDedup::default(),
            &|_, _| &catalogs,
            &super::positional::WriteScan {
                source: None,
                anchors: &[],
                uncertainty: &uncertainty,
            },
        );
        let findings = findings.finish();
        assert_eq!(findings.len(), 2);
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("trigger-maintained")));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("generated column")));
    }
}

fn votes_catalog(order: Option<Vec<String>>) -> Catalogs {
    let mut columns = crate::codebase::postgres::GeneratedTableColumns::default();
    columns.insert_table(crate::codebase::postgres::GeneratedTable {
        name: "votes".to_string(),
        generated: ["created_at".to_string()].into_iter().collect(),
        column_order: order,
    });
    Catalogs {
        catalog: columns.clone(),
        trigger: crate::codebase::postgres::GeneratedTableColumns::default(),
        combined: columns,
        uncertain_tables: Default::default(),
        known_visible: Default::default(),
        search_path: None,
        known_tables: std::collections::BTreeMap::new(),
    }
}

fn positional_messages(order: Option<Vec<String>>, width: Option<usize>) -> Vec<String> {
    let catalogs = votes_catalog(order);
    let mut statement = crate::codebase::postgres::SqlStatementFileFacts::default();
    statement
        .writes
        .push(crate::codebase::postgres::SqlWriteFact {
            table: "votes".to_string(),
            columns: crate::codebase::postgres::SqlWriteColumns::Positional(width),
            line: 1,
            column: 1,
            column_keys: None,
            self_assignment_only: false,
        });
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let uncertainty = super::positional::PositionalUncertainty::Report;
    extend_writes(
        &mut findings,
        "writes.sql",
        &[statement],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &|_, _| &catalogs,
        &super::positional::WriteScan {
            source: None,
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    findings
        .finish()
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

#[test]
fn unknown_order_requires_values_and_default_values_stay_clean() {
    let unproven = positional_messages(None, Some(2));
    assert_eq!(unproven.len(), 1);
    assert!(unproven[0].contains("column order is unknown"));
    assert!(positional_messages(None, None).is_empty());
    assert!(positional_messages(None, Some(0)).is_empty());
    let order = Some(vec!["id".to_string(), "created_at".to_string()]);
    assert!(positional_messages(order.clone(), None).is_empty());
    assert!(positional_messages(order.clone(), Some(1)).is_empty());
    let hit = positional_messages(order, Some(2));
    assert_eq!(hit.len(), 1);
    assert!(hit[0].contains("votes.created_at"));
}

#[test]
fn uncertain_creation_reports_and_advises_at_the_migration_write() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::postgres::{
        extract_migration_facts, extract_sql_statement_facts, SchemaCatalog,
    };
    use crate::codebase::rules::postgres_no_generated_column_writes::{compile_options, Options};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace",
    );
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/final-review-write-namespace/creation-replay-branches.sql"
    ));
    let mut migration = extract_migration_facts(source);
    migration.path = root.join("creation-replay-branches.sql");
    let schema = [&migration];
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let snapshot = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let baseline = super::super::catalog::before_migrations(&snapshot, &schema).unwrap();
    let options = compile_options(&Options::default()).unwrap();
    let tables = super::super::catalog::live_tables(&schema, &baseline);
    let catalogs = Catalogs::build(&tables, &options);
    assert!(catalogs.known_complete("audit.visible_case"));
    assert!(catalogs
        .catalog
        .get("audit.visible_case")
        .unwrap()
        .generated
        .contains("derived"));
    assert!(catalogs.uncertain_creation("ambiguous_case"));
    assert!(catalogs.combined.get("ambiguous_case").is_none());
    assert!(!catalogs.known_complete("extinct"));

    let statement = extract_sql_statement_facts(source);
    assert_eq!(statement.writes.len(), 1);
    let write = &statement.writes[0];
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let fact_map = CheckFactMap::default();
    let profile = crate::codebase::postgres::EmbeddedSqlOptions::default();
    for uncertainty in [
        super::positional::PositionalUncertainty::Report,
        super::positional::PositionalUncertainty::Advise(&fact_map, &profile),
    ] {
        extend_writes(
            &mut findings,
            "creation-replay-branches.sql",
            std::slice::from_ref(&statement),
            &mut crate::codebase::rules::VariantFindingDedup::default(),
            &|_, _| &catalogs,
            &super::positional::WriteScan {
                source: Some(source),
                anchors: &[],
                uncertainty: &uncertainty,
            },
        );
    }
    let findings = findings.finish();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, write.line);
    assert!(findings[0]
        .message
        .contains("whether CREATE TABLE IF NOT EXISTS ran"));
    let verdicts = fact_map.sql_verdicts();
    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0].subcheck, "generated-write");
    assert!(verdicts[0].residual_reasons[0].contains("`ambiguous_case`"));
}

#[test]
fn unresolved_target_checks_legacy_names_unknown_order_and_whole_row_writes() {
    use crate::codebase::postgres::{SqlWriteColumns, SqlWriteFact};
    use no_mistakes_postgres_sql::types::SqlCreationNamespace;

    let mut catalogs = votes_catalog(None);
    catalogs.search_path = Some(SqlCreationNamespace::Unresolved);
    for (columns, expected) in [
        (SqlWriteColumns::Named(vec!["Created_At".into()]), true),
        (SqlWriteColumns::Named(vec!["id".into()]), false),
        (SqlWriteColumns::Positional(Some(1)), true),
        (SqlWriteColumns::All, true),
    ] {
        let write = SqlWriteFact {
            table: "votes".into(),
            columns,
            line: 1,
            column: 1,
            column_keys: None,
            self_assignment_only: false,
        };
        assert_eq!(
            catalogs.uncertain_write_target(&catalogs.combined, &write),
            expected,
            "{:?}",
            write.columns
        );
    }
}
