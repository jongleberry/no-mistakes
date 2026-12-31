use crate::postgres::check_analysis::file::test_support::collect_file_facts;
use crate::postgres::{EmbeddedSqlOptions, EmbeddedSqlRuleScan, SchemaCatalog};
use crate::{CheckFactMapPostgresExt as _, CheckFileFactsPostgresExt as _};
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan, CheckFileFacts};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn unproven_member_spans_follow_rule_path_filters() {
    let source = "export function u(db: { query(text: string): unknown }) {\n  db.query(\"SELECT id FROM users WHERE x = 1\");\n}\n";
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(Path::new("query.ts")).unwrap();
    let parsed = oxc_parser::Parser::new(&allocator, source, source_type).parse();
    let root = Path::new("/repo");
    let path = Path::new("/repo/src/legacy/old.ts");
    let profile = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    let direct = crate::postgres::check_analysis::file::embedded::prepared_embedded_sql(
        root,
        path,
        source,
        &parsed.program,
        &CheckFactPlan {
            embedded_sql_options: vec![profile.clone()],
            ..Default::default()
        },
    );
    assert_eq!(direct[0].1.unproven_member_queries.len(), 1);
    assert!(direct[0].1.record_unproven_spans);
    assert!(direct[0].1.postgres_rule_ids.is_empty());
    let excluded = EmbeddedSqlRuleScan::new(
        "postgres-required-predicates",
        &[],
        &["src/legacy/**".into()],
    )
    .unwrap();
    let dropped = crate::postgres::check_analysis::file::embedded::prepared_embedded_sql(
        root,
        path,
        source,
        &parsed.program,
        &CheckFactPlan {
            embedded_sql_options: vec![profile.clone()],
            embedded_sql_rule_ids: [(profile.clone(), vec![excluded])].into(),
            ..Default::default()
        },
    );
    assert!(dropped[0].1.unproven_member_queries.is_empty());
    assert!(!dropped[0].1.record_unproven_spans);
    let included = EmbeddedSqlRuleScan::new(
        "postgres-required-predicates",
        &["src/legacy/**".into()],
        &[],
    )
    .unwrap();
    let again = EmbeddedSqlRuleScan::new("postgres-required-predicates", &[], &[]).unwrap();
    let counted = crate::postgres::check_analysis::file::embedded::prepared_embedded_sql(
        root,
        path,
        source,
        &parsed.program,
        &CheckFactPlan {
            embedded_sql_options: vec![profile.clone()],
            embedded_sql_rule_ids: [(profile, vec![included, again])].into(),
            ..Default::default()
        },
    );
    assert_eq!(counted[0].1.unproven_member_queries.len(), 1);
    assert!(counted[0].1.record_unproven_spans);
    assert_eq!(
        counted[0].1.postgres_rule_ids,
        ["postgres-required-predicates".to_string()]
    );
}

#[test]
fn legacy_embedded_sql_demand_uses_the_default_profile() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conflict-ordering/shared-prepared");
    let file = root.join("src/queries.ts");
    let facts = collect_file_facts(
        &root,
        &file,
        &CheckFactPlan {
            embedded_sql: true,
            ..CheckFactPlan::default()
        },
        None,
    )
    .expect("embedded SQL fixture is parsed");

    assert_eq!(facts.postgres().embedded_sql.len(), 1);
    assert_eq!(
        facts.postgres().embedded_sql[0].0.as_ref(),
        &EmbeddedSqlOptions::default()
    );
    assert!(facts.postgres().embedded_sql[0].1.calls.is_empty());
}

#[test]
fn prepared_postgres_fact_accessors_preserve_missing_and_load_errors() {
    let missing_file = PathBuf::from("missing.ts");
    let empty_file = PathBuf::from("empty.ts");
    let invalid_file = PathBuf::from("invalid.ts");
    let mut ts = no_mistakes_core::codebase::ts_source::FileIdMap::default();
    ts.insert(empty_file.clone(), Arc::new(CheckFileFacts::default()));
    let mut invalid = CheckFileFacts::default();
    invalid.parse_error = Some("source parse failed".to_string());
    ts.insert(invalid_file.clone(), Arc::new(invalid));
    let mut facts = CheckFactMap::default();
    facts.ts = ts;
    facts.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
        catalogs: std::collections::BTreeMap::from([
            (
                "broken.json".to_string(),
                Err(Arc::new(anyhow::anyhow!("catalog load failed"))),
            ),
            (
                "valid.json".to_string(),
                Ok(Arc::new(SchemaCatalog::default())),
            ),
        ]),
        ..Default::default()
    }
    .into_payload();
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);

    assert!(facts
        .embedded_sql(&missing_file, &options)
        .unwrap_err()
        .to_string()
        .contains("prepared facts are missing"));
    assert_eq!(
        facts
            .embedded_sql(&empty_file, &options)
            .unwrap_err()
            .to_string(),
        "prepared embedded SQL projection is missing"
    );
    assert_eq!(
        facts
            .embedded_sql(&invalid_file, &options)
            .unwrap_err()
            .to_string(),
        "source parse failed"
    );
    assert_eq!(
        facts
            .postgres_schema_catalog("broken.json")
            .unwrap_err()
            .to_string(),
        "catalog load failed"
    );
    assert_eq!(
        facts
            .postgres_schema_catalog("missing.json")
            .unwrap_err()
            .to_string(),
        "prepared schema catalog is missing for schemaCatalogPath missing.json"
    );
    facts
        .postgres_schema_catalog("./valid.json")
        .expect("normalized prepared catalog is returned");
}

#[test]
fn ordering_catalog_accessor_distinguishes_complete_and_ordering_catalogs() {
    let loaded = SchemaCatalog::from_json_value(
        "catalog.json",
        serde_json::json!({ "formatVersion": 2, "coverage": "ordering" }),
    )
    .unwrap();
    let mut facts = CheckFactMap::default();
    assert!(facts.postgres_ordering_catalog("../catalog.json").is_err());
    facts
        .postgres_catalogs_mut()
        .insert("catalog.json".into(), Ok(Arc::new(loaded)));
    assert!(facts.postgres_ordering_catalog("catalog.json").is_ok());
    assert!(facts
        .postgres_schema_catalog("catalog.json")
        .unwrap_err()
        .to_string()
        .contains("requires a complete schema catalog"));
}
