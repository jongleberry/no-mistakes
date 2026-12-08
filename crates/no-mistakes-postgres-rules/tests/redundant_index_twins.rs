use no_mistakes_postgres_engine::{SchemaCatalog, SqlVerdictStatus};
use no_mistakes_postgres_rules::redundant_index::{twins, DEFAULT_ALLOW_DIRECTIVE, RULE_ID};
use no_mistakes_postgres_sql::{extract_migration_facts, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct FsSources;

impl RuleSources for FsSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.read_path(path)
    }
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins")
}

fn load_catalog_and_migration() -> (PathBuf, SchemaCatalog, SqlSchemaFileFacts) {
    let root = fixture_root();
    let catalog_json = std::fs::read_to_string(root.join("schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&catalog_json).unwrap();
    let migration_path = root.join("migrations/001.sql");
    let sql = std::fs::read_to_string(&migration_path).unwrap();
    let mut facts = extract_migration_facts(&sql);
    facts.set_path(migration_path);
    (root, catalog, facts)
}

#[test]
fn narrower_partial_twins_reports_violations_abstains_and_respects_reasons() {
    let (root, catalog, facts) = load_catalog_and_migration();
    let reasons = BTreeMap::from([(
        "events.excluded_owner".to_string(),
        "The legacy lookup plan uses this index.".to_string(),
    )]);
    let catalog_file = root.join("schema.json");
    let evaluation = twins::evaluate(
        &root,
        twins::CatalogInput {
            path: "schema.json",
            file: Some(&catalog_file),
            schema: &catalog,
        },
        &[twins::SchemaInput::Facts(&facts)],
        &FsSources,
        DEFAULT_ALLOW_DIRECTIVE,
        &reasons,
    )
    .expect("evaluate narrower partial twins");

    assert!(evaluation.failures.is_empty(), "{:#?}", evaluation.failures);
    assert_eq!(
        evaluation.advisories.len(),
        14,
        "{:#?}",
        evaluation.advisories
    );

    let violations: Vec<_> = evaluation
        .advisories
        .iter()
        .filter(|verdict| verdict.status == SqlVerdictStatus::Violation)
        .collect();
    let abstains: Vec<_> = evaluation
        .advisories
        .iter()
        .filter(|verdict| verdict.status == SqlVerdictStatus::Abstain)
        .collect();
    assert_eq!(violations.len(), 10, "{violations:#?}");
    assert_eq!(abstains.len(), 4, "{abstains:#?}");

    for (expected_file, expected_index) in [
        ("migrations/001.sql", "events.premium_owner"),
        ("migrations/001.sql", "events.legacy_owner"),
        ("migrations/001.sql", "events.unreviewed_owner"),
        ("migrations/001.sql", "events.tier_premium"),
        ("migrations/001.sql", "events.upper_report_owner"),
        (
            "migrations/001.sql",
            "events_reporting.events_reporting_premium",
        ),
        ("migrations/001.sql", "events.foo_owner"),
        ("migrations/001.sql", r#"events."Daily.Owner""#),
        ("migrations/001.sql", "events.unnamed_neighbor_owner"),
        ("schema.json", "events.generated_owner"),
    ] {
        assert!(
            violations.iter().any(|verdict| {
                verdict.rule == RULE_ID
                    && verdict.subcheck == "narrower-partial-twin"
                    && verdict.advisory
                    && verdict.file == expected_file
                    && verdict
                        .residual_reasons
                        .iter()
                        .any(|reason| reason.contains(expected_index))
            }),
            "missing expected violation for {expected_index} in {expected_file}: {violations:#?}"
        );
    }

    for unparsed in [
        "events.multiple_index_statements",
        "events.non_index_definition",
        "events.unparsed_definition",
        "events.unparsed_predicate",
    ] {
        assert!(
            abstains.iter().any(|verdict| {
                verdict.file == "schema.json"
                    && verdict
                        .residual_reasons
                        .iter()
                        .any(|reason| reason.contains(unparsed))
            }),
            "missing expected abstain for {unparsed}: {abstains:#?}"
        );
    }

    for suppressed in [
        "events.trial_owner",
        "events.retained_owner",
        "events.upper_reason_owner",
        r#"events."Foo_owner""#,
        "events.uescape_owner",
        "events.excluded_owner",
    ] {
        assert!(
            evaluation.advisories.iter().all(|verdict| {
                verdict
                    .residual_reasons
                    .iter()
                    .all(|reason| !reason.contains(suppressed))
            }),
            "unexpected advisory for suppressed index {suppressed}: {:#?}",
            evaluation.advisories
        );
    }
}

#[test]
fn narrower_partial_twins_without_sql_inputs_attributes_violations_to_catalog() {
    let (root, catalog, _facts) = load_catalog_and_migration();
    let catalog_file = root.join("schema.json");
    let evaluation = twins::evaluate(
        &root,
        twins::CatalogInput {
            path: "schema.json",
            file: Some(&catalog_file),
            schema: &catalog,
        },
        &[],
        &FsSources,
        DEFAULT_ALLOW_DIRECTIVE,
        &BTreeMap::new(),
    )
    .expect("evaluate without SQL creator files");

    assert!(evaluation.failures.is_empty(), "{:#?}", evaluation.failures);
    assert!(
        evaluation.advisories.iter().any(|verdict| {
            verdict.status == SqlVerdictStatus::Violation
                && verdict.file == "schema.json"
                && verdict
                    .residual_reasons
                    .iter()
                    .any(|reason| reason.contains("events.trial_owner"))
        }),
        "{:#?}",
        evaluation.advisories
    );
    assert!(
        evaluation.advisories.iter().any(|verdict| {
            verdict.status == SqlVerdictStatus::Violation
                && verdict.file == "schema.json"
                && verdict
                    .residual_reasons
                    .iter()
                    .any(|reason| reason.contains("events.premium_owner"))
        }),
        "{:#?}",
        evaluation.advisories
    );
    assert!(evaluation
        .advisories
        .iter()
        .all(|verdict| verdict.file == "schema.json"));
}

#[test]
fn narrower_partial_twins_output_is_deterministic_across_runs() {
    let (root, catalog, facts) = load_catalog_and_migration();
    let reasons = BTreeMap::from([(
        "events.excluded_owner".to_string(),
        "The legacy lookup plan uses this index.".to_string(),
    )]);
    let catalog_file = root.join("schema.json");
    let first = twins::evaluate(
        &root,
        twins::CatalogInput {
            path: "schema.json",
            file: Some(&catalog_file),
            schema: &catalog,
        },
        &[twins::SchemaInput::Facts(&facts)],
        &FsSources,
        DEFAULT_ALLOW_DIRECTIVE,
        &reasons,
    )
    .expect("first run");
    let second = twins::evaluate(
        &root,
        twins::CatalogInput {
            path: "schema.json",
            file: Some(&catalog_file),
            schema: &catalog,
        },
        &[twins::SchemaInput::Facts(&facts)],
        &FsSources,
        DEFAULT_ALLOW_DIRECTIVE,
        &reasons,
    )
    .expect("second run");

    let summarize = |eval: &twins::TwinsEvaluation| -> Vec<_> {
        eval.advisories
            .iter()
            .map(|v| (v.file.clone(), v.span, v.status, v.residual_reasons.clone()))
            .collect()
    };
    let first_summary = summarize(&first);
    assert_eq!(first_summary.len(), 14);
    assert_eq!(first_summary, summarize(&second));
    assert_eq!(first.failures, second.failures);
}
