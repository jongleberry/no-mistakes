use super::*;
use crate::codebase::postgres::{SqlCreateIndexMetadata, SqlIndexParam};
use std::path::Path;

// Output cases moved to cli_postgres_snapshot_redundant_index.

fn param(name: &str, ordering: Option<&str>, nulls: Option<&str>) -> SqlIndexParam {
    SqlIndexParam {
        name: Some(name.to_string()),
        expression: name.to_string(),
        ordering: ordering.map(str::to_string),
        nulls_ordering: nulls.map(str::to_string),
        ..Default::default()
    }
}

fn idx(name: &str, columns: Vec<SqlIndexParam>) -> SqlCreateIndexMetadata {
    SqlCreateIndexMetadata {
        table_name: "events".to_string(),
        name: Some(name.to_string()),
        leading_column: columns.first().and_then(|column| column.name.clone()),
        columns,
        ..Default::default()
    }
}

fn live<'a>(index: &'a SqlCreateIndexMetadata) -> redundancy::LiveIndex<'a> {
    redundancy::LiveIndex {
        rel: "migrations/001.sql".to_string(),
        path: Path::new("migrations/001.sql"),
        index,
    }
}

#[test]
fn option_defaults_use_schema_sql_include() {
    let compiled = compile_options(&Options::default());
    assert_eq!(
        compiled.schema.sql_include,
        crate::codebase::postgres::PostgresSchemaOptions::default().sql_include
    );
    assert!(compiled.allowed_indexes.is_empty());
    assert_eq!(compiled.allow_directive, "redundant-index-allow");
}

#[test]
fn prefix_helpers_cover_predicate_include_and_sort() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let long = idx(
        "long",
        vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(&live(&short), &live(&long)));
    let unique = SqlCreateIndexMetadata {
        unique: true,
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&unique),
        &live(&long)
    ));
    let other_pred = SqlCreateIndexMetadata {
        predicate_key: Some("deleted_at is null".to_string()),
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&other_pred),
        &live(&long)
    ));
    let include_short = SqlCreateIndexMetadata {
        include_columns: vec!["status".to_string()],
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&include_short),
        &live(&long)
    ));
    let include_long = SqlCreateIndexMetadata {
        include_columns: vec!["status".to_string()],
        ..long.clone()
    };
    assert!(redundancy::is_redundant_prefix(
        &live(&include_short),
        &live(&include_long)
    ));
    let desc = idx(
        "desc",
        vec![param("created_at", Some("desc"), Some("last"))],
    );
    let desc_long = idx(
        "desc_long",
        vec![
            param("created_at", Some("desc"), None),
            param("topic_id", None, None),
        ],
    );
    assert!(!redundancy::is_redundant_prefix(
        &live(&desc),
        &live(&desc_long)
    ));
    let desc_match = idx(
        "desc_match",
        vec![
            param("created_at", Some("desc"), Some("last")),
            param("topic_id", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(
        &live(&desc),
        &live(&desc_match)
    ));
    let gin = SqlCreateIndexMetadata {
        access_method: "gin".to_string(),
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(&live(&gin), &live(&long)));
    let unnamed = SqlCreateIndexMetadata {
        name: None,
        ..short.clone()
    };
    assert!(redundancy::is_redundant_prefix(
        &live(&unnamed),
        &live(&long)
    ));
    let empty = idx("empty", Vec::new());
    assert!(!redundancy::is_redundant_prefix(
        &live(&empty),
        &live(&long)
    ));
}

#[test]
fn directive_on_line_ignores_empty_or_missing_lines() {
    assert!(!scan::directive_on_line("", 0, "redundant-index-allow"));
    assert!(!scan::directive_on_line("CREATE INDEX idx ON t (a)", 1, ""));
    assert!(scan::directive_on_line(
        "CREATE INDEX idx ON t (a); -- skip-index",
        1,
        "skip-index"
    ));
}

#[test]
fn different_tables_are_not_redundant() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let other = SqlCreateIndexMetadata {
        table_name: "other".to_string(),
        columns: vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
        ..idx("long", vec![param("topic_id", None, None)])
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&short),
        &live(&other)
    ));
}

#[test]
fn omitted_btree_sort_options_match_asc_nulls_last() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let long = idx(
        "long",
        vec![
            param("topic_id", Some("asc"), Some("last")),
            param("created_at", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(&live(&short), &live(&long)));
    let first = idx("first", vec![param("topic_id", Some("asc"), Some("first"))]);
    assert!(!redundancy::is_redundant_prefix(
        &live(&first),
        &live(&long)
    ));
}

#[test]
fn omitted_desc_nulls_default_to_first_not_last() {
    let omitted = idx("omitted", vec![param("created_at", Some("desc"), None)]);
    let last = idx(
        "last",
        vec![
            param("created_at", Some("desc"), Some("last")),
            param("topic_id", None, None),
        ],
    );
    assert!(!redundancy::is_redundant_prefix(
        &live(&omitted),
        &live(&last)
    ));
    let first = idx(
        "first",
        vec![
            param("created_at", Some("desc"), Some("first")),
            param("topic_id", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(
        &live(&omitted),
        &live(&first)
    ));
}

#[test]
fn numeric_filename_prefixes_sort_before_lexicographic_digits() {
    use super::order::cmp_sql_rel;
    use std::cmp::Ordering;
    assert_eq!(cmp_sql_rel("2.sql", "10.sql"), Ordering::Less);
    assert_eq!(
        cmp_sql_rel("migrations/V2__create.sql", "migrations/V10__drop.sql"),
        Ordering::Less
    );
    assert_eq!(
        cmp_sql_rel("migrations/2.sql", "other/10.sql"),
        Ordering::Less
    );
    assert_eq!(
        cmp_sql_rel("migrations/notes.sql", "migrations/schema.sql"),
        "migrations/notes.sql".cmp("migrations/schema.sql")
    );
    let overflow = format!("migrations/{}.sql", "9".repeat(40));
    assert_eq!(
        cmp_sql_rel(&overflow, "migrations/1.sql"),
        overflow.as_str().cmp("migrations/1.sql")
    );
}

#[test]
fn describe_index_falls_back_to_columns_for_unnamed_indexes() {
    let unnamed = SqlCreateIndexMetadata {
        name: None,
        columns: vec![
            param("topic_id", None, None),
            SqlIndexParam {
                name: None,
                ..Default::default()
            },
        ],
        ..idx("unused", vec![param("topic_id", None, None)])
    };
    let described = redundancy::describe_index(&unnamed);
    assert!(described.contains("implicit index"));
    assert!(described.contains("<expr>"));
}

#[test]
fn missing_overlay_source_is_unanalyzable() {
    let root = std::env::temp_dir().join("nm-3387-redundant-absent");
    let path = root.join("migrations").join("001.sql");
    let shorter = idx("idx_events__topic_id", vec![param("topic_id", None, None)]);
    let mut longer = idx(
        "idx_events__topic_id__created_at",
        vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
    );
    longer.line = 2;
    longer.source_order = 1;
    let mut facts = crate::codebase::check_facts::CheckFactMap::default();
    facts.postgres_mut().schema.insert(
        path.clone(),
        Ok(std::sync::Arc::new(
            crate::codebase::postgres::SqlSchemaFileFacts {
                path: path.clone(),
                indexes: vec![shorter, longer],
                ..Default::default()
            },
        )),
    );
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    let findings = scan::scan(
        &root,
        &compile_options(&Options::default()),
        &[path],
        &sources,
        &facts,
    )
    .expect("prepared schema facts");
    assert!(
        findings.iter().any(|finding| {
            finding.target.as_deref() == Some("unanalyzable")
                && finding.message.contains("cannot read source")
        }),
        "{findings:?}"
    );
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
    let findings = scan::scan(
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
    let error = scan::scan(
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
