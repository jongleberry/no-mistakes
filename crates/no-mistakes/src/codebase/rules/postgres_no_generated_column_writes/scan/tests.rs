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
        base: std::sync::Arc::new(super::history::catalogs::CatalogBase {
            catalog: generated,
            trigger,
            combined,
            known_tables: tables
                .iter()
                .map(|(name, table)| (name.clone(), table.is_complete()))
                .collect(),
            ..Default::default()
        }),
        search_path: None,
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
        base: std::sync::Arc::new(super::history::catalogs::CatalogBase {
            catalog: columns.clone(),
            combined: columns,
            ..Default::default()
        }),
        search_path: None,
    }
}

fn positional_messages(
    order: Option<Vec<String>>,
    width: Option<usize>,
    default_values: bool,
) -> Vec<String> {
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
            default_values,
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
    let unproven = positional_messages(None, Some(2), false);
    assert_eq!(unproven.len(), 1);
    assert!(unproven[0].contains("column order is unknown"));
    assert!(positional_messages(None, None, true).is_empty());
    let unknown_source_unordered = positional_messages(None, None, false);
    assert_eq!(unknown_source_unordered.len(), 1);
    assert!(unknown_source_unordered[0].contains("column order is unknown"));
    assert!(positional_messages(None, Some(0), false).is_empty());
    let order = Some(vec!["id".to_string(), "created_at".to_string()]);
    assert!(positional_messages(order.clone(), None, true).is_empty());
    let unknown_source_ordered = positional_messages(order.clone(), None, false);
    assert_eq!(unknown_source_ordered.len(), 1);
    assert!(unknown_source_ordered[0].contains("source width is unknown"));
    assert!(positional_messages(order.clone(), Some(1), false).is_empty());
    let hit = positional_messages(order, Some(2), false);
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
            default_values: false,
        };
        assert_eq!(
            catalogs.uncertain_write_target(&catalogs.combined, &write),
            expected,
            "{:?}",
            write.columns
        );
    }
}

#[test]
fn scoped_target_follows_search_path_order_before_pg_temp() {
    use no_mistakes_postgres_sql::types::SqlCreationNamespace;

    let mut catalogs = votes_catalog(None);
    let base = std::sync::Arc::make_mut(&mut catalogs.base);
    base.known_tables.insert("audit.ordered_temp".into(), true);
    base.known_tables.insert("pg_temp.ordered_temp".into(), true);
    let ordered = SqlCreationNamespace::Ordered(vec!["audit".into(), "pg_temp".into()]);
    assert_eq!(
        catalogs.scoped_target("ordered_temp", &ordered).as_deref(),
        Some("audit.ordered_temp")
    );
    let public_first = SqlCreationNamespace::Ordered(vec!["public".into(), "pg_temp".into()]);
    assert_eq!(
        catalogs.scoped_target("ordered_temp", &public_first).as_deref(),
        Some("pg_temp.ordered_temp")
    );
}

#[test]
fn guarded_generated_column_keeps_positional_uncertainty_and_default_values_stay_clean() {
    use crate::codebase::postgres::{
        extract_migration_facts, extract_sql_statement_facts, SchemaCatalog,
    };
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/catalog-replay-lifetimes",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let snapshot = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let mut migration = extract_migration_facts(
        "INSERT INTO ordered_items VALUES (1, 2);\n\
         ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;\n\
         INSERT INTO ordered_items DEFAULT VALUES;\n",
    );
    migration.path = root.join("migration.sql");
    let schema = [&migration];
    let baseline = catalog::before_migrations(&snapshot, &schema).unwrap();
    let options = compile_options(&Options::default()).unwrap();
    let tables = catalog::tables_before(&schema, &migration.path, 1, 1, &baseline);
    let catalogs = Catalogs::build(&tables, &options);
    let meta = catalogs.combined.get("ordered_items").expect("retained pending table");
    assert!(meta.column_order.is_none());
    let uncertainty = super::positional::PositionalUncertainty::Report;
    let positional = extract_sql_statement_facts("INSERT INTO ordered_items VALUES (1, 2);");
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    extend_writes(
        &mut findings,
        "migration.sql",
        &[positional],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &|_, _| &catalogs,
        &super::positional::WriteScan {
            source: None,
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    assert_eq!(findings.finish().len(), 1);

    let named = extract_sql_statement_facts("INSERT INTO ordered_items (id) VALUES (1);");
    let mut named_findings = crate::codebase::rules::PostgresFindings::default();
    extend_writes(
        &mut named_findings,
        "migration.sql",
        &[named],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &|_, _| &catalogs,
        &super::positional::WriteScan {
            source: None,
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    assert!(named_findings.finish().is_empty());

    let mut uncertain = Catalogs::build(&tables, &options);
    std::sync::Arc::make_mut(&mut uncertain.base)
        .uncertain_tables
        .insert("ordered_items".into());
    let default_values = extract_sql_statement_facts("INSERT INTO ordered_items DEFAULT VALUES;");
    let mut default_findings = crate::codebase::rules::PostgresFindings::default();
    extend_writes(
        &mut default_findings,
        "migration.sql",
        &[default_values],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &|_, _| &uncertain,
        &super::positional::WriteScan {
            source: None,
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    assert!(default_findings.finish().is_empty());
}

#[test]
fn reset_and_local_commit_ambient_paths_retain_generated_column_writes() {
    use crate::codebase::postgres::{extract_migration_facts, extract_sql_statement_facts};
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };

    let sql = "\
CREATE TABLE items (id integer);
SET search_path TO audit;
RESET search_path;
ALTER TABLE items ADD COLUMN doubled integer GENERATED ALWAYS AS (id * 2) STORED;
UPDATE items SET doubled = 4;
BEGIN;
SET LOCAL search_path TO audit;
COMMIT;
ALTER TABLE items ADD COLUMN tripled integer GENERATED ALWAYS AS (id * 3) STORED;
UPDATE items SET tripled = 6;
";
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let baseline = catalog::LiveTables::default();
    let options = compile_options(&Options::default()).unwrap();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = super::history::snapshots(
        &schema,
        &migration,
        std::slice::from_ref(&statement),
        &options,
        &baseline,
    );
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let uncertainty = super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| &snapshots[&super::history::snapshot_key(&migration, line, column)];
    extend_writes(
        &mut findings,
        "migration.sql",
        &[statement],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &lookup,
        &super::positional::WriteScan {
            source: Some(sql),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    let msgs: Vec<_> = findings.finish().into_iter().map(|f| f.message).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("doubled")));
    assert!(msgs.iter().any(|m| m.contains("tripled")));
}

#[test]
fn search_path_only_changes_reuse_shared_catalog_base() {
    use crate::codebase::postgres::{extract_migration_facts, extract_sql_statement_facts};
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };

    let sql = "\
CREATE TABLE public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
SET search_path TO public;
INSERT INTO items (id) VALUES (1);
SET search_path TO audit;
INSERT INTO items (id) VALUES (2);
SET search_path TO reporting;
INSERT INTO items (id) VALUES (3);
";
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let baseline = catalog::LiveTables::default();
    let options = compile_options(&Options::default()).unwrap();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = super::history::snapshots(
        &schema,
        &migration,
        std::slice::from_ref(&statement),
        &options,
        &baseline,
    );
    assert_eq!(snapshots.len(), 3);
    let mut bases = snapshots.values().map(|catalog| &catalog.base);
    let first = bases.next().unwrap();
    assert!(bases.all(|other| std::sync::Arc::ptr_eq(first, other)));
}

#[test]
fn dropped_view_unblocks_guarded_replacement_and_retires_unresolved_adds_per_schema() {
    use crate::codebase::postgres::{
        extract_migration_facts, extract_sql_statement_facts, SchemaCatalog,
    };
    use crate::codebase::rules::postgres_no_generated_column_writes::{
        catalog, compile_options, Options,
    };

    let catalog_json = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","schema":"public","tables":{},"views":{"public.items":{"materialized":false,"definition":"SELECT 1 AS id"}}}"#,
    )
    .unwrap();
    let sql = "\
DROP VIEW public.items;
CREATE TABLE IF NOT EXISTS public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.items SET g = 1;
CREATE TABLE audit.other (id integer);
CREATE TABLE public.other (id integer);
SET search_path TO \"$user\", public;
ALTER TABLE other ADD COLUMN col integer GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE public.other DROP COLUMN IF EXISTS col;
ALTER TABLE public.other ADD COLUMN col integer;
UPDATE public.other SET col = 1;
UPDATE audit.other SET col = 1;
";
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let baseline = catalog::before_migrations(&catalog_json, &schema).unwrap();
    let options = compile_options(&Options::default()).unwrap();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = super::history::snapshots(
        &schema,
        &migration,
        std::slice::from_ref(&statement),
        &options,
        &baseline,
    );
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let uncertainty = super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| &snapshots[&super::history::snapshot_key(&migration, line, column)];
    extend_writes(
        &mut findings,
        "migration.sql",
        &[statement],
        &mut crate::codebase::rules::VariantFindingDedup::default(),
        &lookup,
        &super::positional::WriteScan {
            source: Some(sql),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    let summary: Vec<_> = findings
        .finish()
        .into_iter()
        .map(|f| (f.line, f.target.unwrap_or_default(), f.message))
        .collect();
    assert_eq!(summary.len(), 2, "{summary:?}");
    assert_eq!((summary[0].0, summary[0].1.as_str()), (3, "g"));
    assert_eq!((summary[1].0, summary[1].1.as_str()), (11, "unanalyzable"));
}
