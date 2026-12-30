use super::*;
use std::path::Path;

fn fixture_rule_options(yaml: &str) -> no_mistakes_rule_kernel::config::rules::RuleOptions {
    serde_yaml::from_str(yaml).expect("parse fixture rule options")
}

// Evaluator unit tests moved to crates/no-mistakes-postgres-rules/tests/redundant_index.rs.
// Output cases moved to cli_postgres_snapshot_redundant_index.

#[test]
fn partial_index_advice_uses_the_origin_of_a_catalog_projection() {
    use no_mistakes_core::codebase::postgres::{SchemaCatalog, SqlVerdictStatus};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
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
    use no_mistakes_core::codebase::postgres::extract_schema_facts;
    use no_mistakes_core::codebase::ts_source::FileInventory;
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
    facts.insert_postgres_schema_file(paths[0].clone(), Arc::new(schema));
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
        Unanalyzable::Report,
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
    use no_mistakes_core::codebase::check_facts::CheckFactMap;
    use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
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
        Unanalyzable::Report,
    )
    .unwrap_err();
    let diagnostic = format!("{error:#}");
    assert!(diagnostic.contains("postgres-redundant-index failed to collect PostgreSQL facts"));
    assert!(diagnostic.contains("0001.sql"), "{diagnostic}");
}

#[test]
fn detect_repeated_definitions_rejects_schema_catalog_mode() {
    use no_mistakes_core::codebase::check_facts::CheckFactMap;
    use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
    use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/catalog-ordering-only");
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: fixture_rule_options(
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
    use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
    use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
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
                options: fixture_rule_options(options),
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

#[test]
fn uncertain_index_comparisons_follow_the_analysis_policy() {
    use no_mistakes_core::codebase::postgres::{extract_schema_facts, SqlVerdictStatus};
    use no_mistakes_core::codebase::ts_source::FileInventory;
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/identical-unknown");
    let paths = ["001.sql", "002.sql"].map(|file| root.join("migrations").join(file));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let mut facts = CheckFactMap::default();
    for file in extract_schema_facts(&root, &sources, &paths).unwrap() {
        facts.insert_postgres_schema_file(file.path.clone(), Arc::new(file));
    }
    let opts = compile_options(&Options {
        sql_include: vec!["migrations/*.sql".into()],
        ..Options::default()
    });
    let run = |policy| scan_sql(&root, &opts, &paths, &sources, &facts, policy).unwrap();
    assert_eq!(
        run(Unanalyzable::Report)[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(run(Unanalyzable::Ignore).is_empty());
    assert!(facts.sql_verdicts().is_empty());
    assert!(run(Unanalyzable::Advise).is_empty());
    let advice = facts.sql_verdicts();
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0].file, "migrations/002.sql");
    assert_eq!(advice[0].status, SqlVerdictStatus::Abstain);
}
