use super::*;
use std::path::Path;

// Evaluator unit tests moved to crates/no-mistakes-postgres-rules/tests/redundant_index.rs.
// Output cases moved to cli_postgres_snapshot_redundant_index.

fn test_audit(root: &Path, count: usize) -> super::super::allow_audit::AllowAudit {
    let rule = crate::config::v2::schema::RuleDef::default();
    let config = crate::config::v2::NoMistakesConfig::default();
    super::super::allow_audit::AllowAudit::new(
        root,
        &config,
        &rule,
        None,
        "allowedIndexes",
        count,
    )
}

#[test]
fn partial_index_advice_uses_the_origin_of_a_catalog_projection() {
    use crate::codebase::postgres::{SchemaCatalog, SqlVerdictStatus};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins");
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = Arc::new(SchemaCatalog::load(&root, "schema.json", sources.as_ref()).unwrap());
    let key = ".no-mistakes/catalog-projections/0.json";
    let options = compile_options(&Options::default());

    for (origin, expected) in [
        (Some("schema.json"), "schema.json"),
        (None, "<postgres-schema>"),
    ] {
        let facts = CheckFactMap::default().with_catalog_projections(
            &Default::default(),
            &BTreeMap::from([(key.into(), origin.map(str::to_owned))]),
            BTreeMap::from([(key.into(), catalog.clone())]),
        );
        let findings =
            advise_narrower_twins(&root, key, &catalog, &[], &sources, &facts, &options).unwrap();
        assert!(findings.is_empty());
        let verdicts = facts.sql_verdicts();
        for status in [SqlVerdictStatus::Abstain, SqlVerdictStatus::Violation] {
            assert!(verdicts
                .iter()
                .any(|verdict| verdict.file == expected && verdict.status == status));
        }
    }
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
        &test_audit(&root, 1),
        &[r#"users."idx.note""#.into()],
    )
    .expect("scan the source overlay");
    let finding = findings
        .iter()
        .find(|finding| finding.message.contains("strict prefix"))
        .expect("the fallback finding survives the allow list");
    assert_eq!(finding.target.as_deref(), Some("users.idx.note"));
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
        &test_audit(&root, 0),
        &[],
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
    let error =
        check_with_files_sources_and_facts(&root, &config, &[], &sources, &CheckFactMap::default())
            .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("detectRepeatedDefinitions requires SQL-file mode (useSchemaCatalog: false)"),
        "{error:#}"
    );
}

#[test]
fn migration_runner_requires_repeated_definitions_and_known_values() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::schema::{RuleDef, RuleScope};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/session-transactions");
    for (options, expected) in [
        (
            "migrationRunner:\n  session: perFile",
            "migrationRunner requires detectRepeatedDefinitions: true",
        ),
        (
            "detectRepeatedDefinitions: true\nmigrationRunner:\n  session: sometimes",
            "unknown variant `sometimes`",
        ),
    ] {
        let config = NoMistakesConfig {
            rules: vec![RuleDef {
                rule: RULE_ID.to_string(),
                scope: Some(RuleScope::Repository),
                options: crate::codebase::postgres::tests::fixture_rule_options(options),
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
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}
