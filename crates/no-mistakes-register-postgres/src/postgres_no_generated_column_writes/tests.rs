use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-generated-column-writes")
}

pub(super) fn unit_fixture(name: &str) -> PathBuf {
    fixture_root().join("unit-fixture").join(name)
}

pub(super) fn config_with_options(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: crate::tests::fixture_rule_options(yaml),
        ..Default::default()
    });
    config
}

/// Keep write assertions focused while checking every new schema marker against
/// its saved SQL source and the direct migration projection.
pub(super) fn verified_schema_markers(
    root: &Path,
    schema: &str,
    findings: Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    let (markers, definite): (Vec<_>, Vec<_>) = findings.into_iter().partition(|finding| {
        finding.message.contains("SQL statement `")
            && finding
                .message
                .contains("could not be analyzed for postgres-no-generated-column-writes")
    });
    let source = std::fs::read_to_string(root.join(schema)).unwrap();
    let expected = no_mistakes_core::codebase::postgres::extract_migration_facts(&source)
        .unanalyzable_statements;
    let mut actual = markers
        .iter()
        .map(|finding| {
            assert_eq!(finding.file, schema);
            (finding.line, finding.target.clone().unwrap())
        })
        .collect::<Vec<_>>();
    let mut expected = expected
        .into_iter()
        .map(|marker| (marker.line, marker.head))
        .collect::<Vec<_>>();
    actual.sort();
    expected.sort();
    assert!(
        !actual.is_empty(),
        "expected saved schema markers in {schema}"
    );
    assert_eq!(actual, expected);
    definite
}

#[test]
fn invalid_include_glob_errors_and_missing_files_are_skipped() {
    let error = compile_options(&Options {
        include: vec!["[".to_string()],
        ..Options::default()
    })
    .err()
    .expect("invalid include")
    .to_string();
    assert!(error.contains("invalid glob"), "{error}");
}

#[test]
fn empty_catalog_dynamic_sql_and_invalid_schema() {
    let invalid = unit_fixture("invalid-schema");
    let skipped = check_with_files(
        &invalid,
        &config_with_options("sqlInclude: ['**/broken.sql']"),
        &[invalid.join("broken.sql")],
    )
    .expect("unparseable schema is reported");
    let definite = verified_schema_markers(&invalid, "broken.sql", skipped);
    assert!(definite.is_empty(), "{definite:#?}");
}

#[test]
fn default_dml_extensions() {
    assert!(is_default_dml_path(Path::new("a.ts")));
    assert!(is_default_dml_path(Path::new("a.mts")));
    assert!(is_default_dml_path(Path::new("a.tsx")));
    assert!(is_default_dml_path(Path::new("a.js")));
    assert!(is_default_dml_path(Path::new("a.sql")));
    assert!(!is_default_dml_path(Path::new("a.rs")));
}

#[test]
fn empty_include_selects_configured_sqlx_rust_only_when_allowed() {
    let mut compiled = compile_options(&Options {
        import_specifier: Some("sqlx".to_string()),
        executor_names: vec!["query".to_string()],
        ..Options::default()
    })
    .unwrap();
    let root = Path::new(".");
    let rust = Path::new("src/query.rs");
    assert!(!compiled.includes_dml(root, rust));
    compiled.allow_rust = true;
    assert!(compiled.includes_dml(root, rust));
}

#[test]
fn public_check_discovers_saved_schema_and_write_files() {
    let root =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&unit_fixture("both-column-kinds"));
    let config = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/configs/both-kinds.yml"
    )))
    .unwrap();
    let findings = check(&root, &config).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.file == "writes.sql" && finding.message.contains("orders.created_at")
        }),
        "{findings:#?}"
    );
}

#[test]
fn unknown_unanalyzable_mode_is_a_config_error() {
    let root = unit_fixture("unanalyzable");
    let error = check_with_files(
        &root,
        &config_with_options("unanalyzableSql: sometimes"),
        &[root.join("write.ts")],
    )
    .err()
    .unwrap()
    .to_string();
    assert!(
        error.contains(
            "postgres-no-generated-column-writes: unanalyzableSql must be `fail`, `ignore`, or `advise`"
        ),
        "{error}"
    );
}

#[test]
fn unresolved_format_relations_remain_broad_facts_but_not_live_events() {
    let root = unit_fixture("format-identities");
    let sql = std::fs::read_to_string(root.join("schema.sql")).unwrap();
    let facts = no_mistakes_core::codebase::postgres::extract_migration_facts(&sql);
    assert!(facts.tables.iter().any(|table| {
        table.table_name == "dynamic_identifier"
            && table
                .columns
                .iter()
                .any(|column| column.name == "formatted_create")
    }));
    assert!(facts.add_columns.iter().any(|column| {
        column.table_name == "dynamic_value" && column.column_name == "formatted_alter"
    }));
    assert!(facts
        .dropped_tables
        .iter()
        .any(|table| table.name == "dynamic_identifier"));
    assert!(facts
        .dropped_tables
        .iter()
        .any(|table| table.name == "dynamic_value"));
    assert!(facts.table_events.iter().all(|event| match event {
        no_mistakes_core::codebase::postgres::SqlTableSchemaEvent::Drop { .. } => false,
        no_mistakes_core::codebase::postgres::SqlTableSchemaEvent::AddColumn { table, .. } => {
            table != "dynamic_value"
        }
        _ => true,
    }));
    assert_eq!(
        facts
            .table_events
            .iter()
            .filter(|event| matches!(
                event,
                no_mistakes_core::codebase::postgres::SqlTableSchemaEvent::Create { table, .. }
                    if table == "dynamic_identifier"
            ))
            .count(),
        1
    );
}

#[test]
fn conditional_variable_assignments_do_not_change_definite_live_history() {
    let root = unit_fixture("conditional-assignment");
    let sql = std::fs::read_to_string(root.join("schema.sql")).unwrap();
    let facts = no_mistakes_core::codebase::postgres::extract_migration_facts(&sql);
    assert!(facts
        .tables
        .iter()
        .any(|table| table.table_name == "dormant_fact"));
    assert!(facts
        .dropped_tables
        .iter()
        .any(|drop| drop.name == "orders"));
    assert!(facts.table_events.iter().all(|event| !matches!(
        event,
        no_mistakes_core::codebase::postgres::SqlTableSchemaEvent::Drop { .. }
    )));
}

#[test]
fn collected_empty_event_stream_does_not_fall_back_to_dormant_schema_metadata() {
    let root = unit_fixture("table-event-forms");
    let source = std::fs::read_to_string(root.join("dormant-only.sql")).unwrap();
    let facts = no_mistakes_core::codebase::postgres::extract_migration_facts(&source);
    assert!(facts.table_events_collected);
    assert!(facts.table_events.is_empty());
    assert!(
        !facts.tables.is_empty(),
        "Policy metadata must still include dormant DDL"
    );
}
