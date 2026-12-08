use super::creators::Creator;
use super::{evaluate, reasons, CatalogInput, SchemaInput};
use crate::redundant_index::{RuleOptions, DEFAULT_ALLOW_DIRECTIVE, RULE_ID};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlVerdictStatus};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct MockSources {
    catalog_path: PathBuf,
    catalog_json: Arc<str>,
}

impl RuleSources for MockSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<Error>> {
        if path == self.catalog_path {
            Ok(Arc::clone(&self.catalog_json))
        } else {
            Err(Arc::new(Error::new(
                ErrorKind::PermissionDenied,
                "permission denied",
            )))
        }
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<Error>> {
        self.read_path(path)
    }
}

#[test]
fn rule_options_validate_checks_mode_combinations_and_reasons() {
    let valid_sql = RuleOptions {
        detect_repeated_definitions: true,
        ..RuleOptions::default()
    };
    valid_sql.validate().expect("SQL mode with repeated check");

    let valid_catalog = RuleOptions {
        use_schema_catalog: true,
        schema_catalog_path: "schema.json".into(),
        advise_narrower_partial_twins: true,
        narrower_partial_twin_reasons: BTreeMap::from([(
            "events.excluded_owner".into(),
            "Measured query plan needs this narrower index.".into(),
        )]),
        ..RuleOptions::default()
    };
    valid_catalog
        .validate()
        .expect("catalog mode with narrower twins");

    let missing_path = RuleOptions {
        use_schema_catalog: true,
        ..RuleOptions::default()
    };
    assert!(missing_path
        .validate()
        .unwrap_err()
        .to_string()
        .contains("useSchemaCatalog requires schemaCatalogPath"));

    let twins_without_catalog = RuleOptions {
        advise_narrower_partial_twins: true,
        ..RuleOptions::default()
    };
    assert!(twins_without_catalog
        .validate()
        .unwrap_err()
        .to_string()
        .contains("adviseNarrowerPartialTwins requires useSchemaCatalog"));

    let repeated_with_catalog = RuleOptions {
        use_schema_catalog: true,
        schema_catalog_path: "schema.json".into(),
        detect_repeated_definitions: true,
        ..RuleOptions::default()
    };
    assert!(repeated_with_catalog
        .validate()
        .unwrap_err()
        .to_string()
        .contains("detectRepeatedDefinitions requires SQL-file mode"));

    let blank_reason = RuleOptions {
        narrower_partial_twin_reasons: BTreeMap::from([(
            "events.excluded_owner".into(),
            "   ".into(),
        )]),
        ..RuleOptions::default()
    };
    assert!(blank_reason
        .validate()
        .unwrap_err()
        .to_string()
        .contains("narrowerPartialTwinReasons requires an index name and a nonempty reason"));
}

#[test]
fn reasons_require_nonempty_directive_on_same_or_unblocked_preceding_line() {
    let sql = concat!(
        "-- redundant-index-allow: Measured lookup needs this index.\n",
        "CREATE INDEX idx_a ON events (owner) WHERE active;\n",
        "-- redundant-index-allow:\n",
        "CREATE INDEX idx_b ON events (owner) WHERE active;\n",
        "SELECT 1; -- redundant-index-allow: Attached to previous SQL line\n",
        "CREATE INDEX idx_c ON events (owner) WHERE active;\n",
        "CREATE INDEX idx_d ON events (owner) WHERE active; CREATE INDEX idx_e ON events (owner) WHERE active; -- redundant-index-allow: Second statement reason\n",
    );
    let tokens = reasons::tokenize(sql);
    let path = Path::new("migrations/001.sql");
    let creator = |line, first_on_line, last_on_line| Creator {
        path,
        line,
        first_on_line,
        last_on_line,
    };

    assert!(reasons::has_reason(
        &tokens,
        creator(2, true, true),
        DEFAULT_ALLOW_DIRECTIVE
    ));
    assert!(!reasons::has_reason(
        &tokens,
        creator(4, true, true),
        DEFAULT_ALLOW_DIRECTIVE
    ));
    assert!(!reasons::has_reason(
        &tokens,
        creator(6, true, true),
        DEFAULT_ALLOW_DIRECTIVE
    ));
    assert!(!reasons::has_reason(
        &tokens,
        creator(7, true, false),
        DEFAULT_ALLOW_DIRECTIVE
    ));
    assert!(reasons::has_reason(
        &tokens,
        creator(7, false, true),
        DEFAULT_ALLOW_DIRECTIVE
    ));
}

#[test]
fn unreadable_schema_input_reports_read_failure_and_still_evaluates_catalog() {
    let catalog_json = include_str!(
        "../../../../../test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins/schema.json"
    );
    let catalog = SchemaCatalog::from_json(catalog_json).expect("load saved catalog");
    let root = Path::new("/virtual/repo");
    let unreadable = root.join("migrations/001.sql");
    let catalog_file = root.join("schema.json");
    let sources = MockSources {
        catalog_path: catalog_file.clone(),
        catalog_json: Arc::from(catalog_json),
    };
    let result = evaluate(
        root,
        CatalogInput {
            path: "schema.json",
            file: Some(&catalog_file),
            schema: &catalog,
        },
        &[SchemaInput::Unreadable(&unreadable)],
        &sources,
        DEFAULT_ALLOW_DIRECTIVE,
        &BTreeMap::new(),
    )
    .expect("evaluate with unreadable schema input");

    assert_eq!(result.failures.len(), 1, "{:#?}", result.failures);
    assert_eq!(result.failures[0].rule, RULE_ID);
    assert_eq!(result.failures[0].file, "migrations/001.sql");
    assert_eq!(result.failures[0].target.as_deref(), Some("unanalyzable"));
    assert!(
        result.failures[0].message.contains("cannot read source"),
        "{}",
        result.failures[0].message
    );
    assert!(
        result.advisories.iter().any(|verdict| {
            verdict.status == SqlVerdictStatus::Violation
                && verdict.file == "schema.json"
                && verdict
                    .residual_reasons
                    .iter()
                    .any(|reason| reason.contains("events.premium_owner"))
        }),
        "{:#?}",
        result.advisories
    );
    assert!(result
        .advisories
        .iter()
        .all(|verdict| verdict.file == "schema.json"));
}

#[test]
fn virtual_catalog_without_file_reports_at_origin_without_reading_disk() {
    let catalog_json = include_str!(
        "../../../../../test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins/schema.json"
    );
    let catalog = SchemaCatalog::from_json(catalog_json).expect("load saved catalog");
    let root = Path::new("/virtual/repo");
    let sources = MockSources {
        catalog_path: root.join("never-opened.json"),
        catalog_json: Arc::from(""),
    };
    let result = evaluate(
        root,
        CatalogInput {
            path: "virtual:postgres-catalog",
            file: None,
            schema: &catalog,
        },
        &[],
        &sources,
        DEFAULT_ALLOW_DIRECTIVE,
        &BTreeMap::new(),
    )
    .expect("evaluate virtual catalog without backing file");

    assert!(result.failures.is_empty(), "{:#?}", result.failures);
    assert!(!result.advisories.is_empty());
    assert!(result
        .advisories
        .iter()
        .all(|v| v.file == "virtual:postgres-catalog" && v.span == (0, 0)));
}
