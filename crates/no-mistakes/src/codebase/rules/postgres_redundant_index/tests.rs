use super::*;
use std::path::Path;

// Evaluator unit tests moved to crates/no-mistakes-postgres-rules/tests/redundant_index.rs.
// Output cases moved to cli_postgres_snapshot_redundant_index.

#[test]
fn option_defaults_use_schema_sql_include() {
    let compiled = compile_options(&Options::default());
    assert_eq!(
        compiled.schema.sql_include,
        crate::codebase::postgres::PostgresSchemaOptions::default().sql_include
    );
    assert!(compiled.eval.allowed_indexes.is_empty());
    assert_eq!(compiled.eval.allow_directive, "redundant-index-allow");
}

#[test]
fn source_overlay_without_table_identity_cannot_use_the_allow_list() {
    use crate::codebase::postgres::extract_schema_facts;
    use crate::codebase::ts_source::FileInventory;
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/quoted-allow-list-identity");
    let paths = [root.join("quoted-index.sql")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let mut schema = extract_schema_facts(&root, &sources, &paths)
        .expect("extract saved index definitions")
        .pop()
        .expect("prepared facts for quoted-index.sql");
    for index in &mut schema.indexes {
        index.table_identity = None;
    }
    let mut facts = CheckFactMap::default();
    facts
        .postgres_mut()
        .schema
        .insert(paths[0].clone(), Ok(Arc::new(schema)));
    let findings = scan_sql(
        &root,
        &compile_options(&Options {
            sql_include: vec!["quoted-index.sql".into()],
            allowed_indexes: vec![r#"users."idx.note""#.into()],
            ..Options::default()
        }),
        &paths,
        &sources,
        &facts,
    )
    .expect("scan the source overlay");
    let finding = findings
        .iter()
        .find(|finding| finding.message.contains("strict prefix"))
        .expect("the fallback finding survives the allow list");
    assert_eq!(finding.target.as_deref(), Some("users.idx.note"));
}

#[test]
fn complete_catalog_reports_stale_allow_list_entries() {
    use crate::codebase::ts_source::FileInventory;
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/quoted-allow-list-identity");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let schema = crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources)
        .expect("load the saved complete catalog");
    let diagnostics = catalog::scan(&schema).expect("scan the complete catalog");
    let options = compile_options(&Options {
        allowed_indexes: vec![r#"users."idx.note""#.into()],
        ..Options::default()
    });
    let findings = catalog::findings("schema.json", &diagnostics, &options);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.starts_with("stale postgres-redundant-index"));
    assert_eq!(findings[0].target.as_deref(), Some(r#"users."idx.note""#));
}

#[test]
fn catalog_scan_requires_complete_coverage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/catalog-ordering-only");
    let sources = SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let schema = crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources)
        .expect("load saved ordering catalog");
    let error = catalog::scan(&schema)
        .err()
        .expect("reject ordering-only catalog");
    assert!(error.to_string().contains("requires a complete catalog"));
}

#[test]
fn missing_prepared_migration_reports_rule_context() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/repeated-partition-and-inheritance");
    let migrations = [root.join("migrations/0001.sql")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&migrations)));
    let error = scan_sql(
        &root,
        &compile_options(&Options::default()),
        &migrations,
        &sources,
        &CheckFactMap::default(),
    )
    .unwrap_err();
    let diagnostic = format!("{error:#}");
    assert!(diagnostic.contains("postgres-redundant-index failed to collect PostgreSQL facts"));
    assert!(diagnostic.contains("0001.sql"), "{diagnostic}");
}

#[test]
fn detect_repeated_definitions_rejects_schema_catalog_mode() {
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::schema::{RuleDef, RuleScope};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/catalog-ordering-only");
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(
                "useSchemaCatalog: true\nschemaCatalogPath: schema.json\ndetectRepeatedDefinitions: true",
            ),
            ..Default::default()
        }],
        ..Default::default()
    };
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let error = check_with_files_sources_and_facts(
        &root,
        &config,
        &[],
        &sources,
        &CheckFactMap::default(),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("detectRepeatedDefinitions requires SQL-file mode (useSchemaCatalog: false)"),
        "{error:#}"
    );
}

#[test]
fn complete_catalog_findings_report_stale_allowed_indexes() {
    let opts = compile_options(&Options {
        allowed_indexes: vec!["events.idx_stale".to_string()],
        ..Options::default()
    });
    let findings = catalog::findings("schema.json", &[], &opts);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(
        findings[0]
            .message
            .contains("stale postgres-redundant-index allowedIndexes entry: events.idx_stale"),
        "{findings:#?}"
    );
}
