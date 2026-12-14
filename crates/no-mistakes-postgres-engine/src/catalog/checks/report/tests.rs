use super::super::{ConflictAllowance, ConflictSeverity};
use super::Reports;
use crate::catalog::supplement::CatalogConflict;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::SchemaProvenance;
use serde::Deserialize;
use std::path::{Path, PathBuf};

fn supplement_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    RepoPath::parse("test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
        .unwrap()
        .to_os_path(root)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportFixture {
    allowances: Vec<ConflictAllowance>,
    migration_file: String,
    trigger_migration_value: String,
    trigger_catalog_value: String,
}

#[test]
fn conflict_reports_redact_definitions_and_escape_untrusted_fields() {
    let fixture: ReportFixture = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture/report-safety.json"
    )))
    .unwrap();
    let mut reports = Reports::new(&fixture.allowances).unwrap();
    let migration = SchemaProvenance::new(fixture.migration_file, 7);
    reports.conflicts(
        &[
            CatalogConflict {
                object: fixture.allowances[0].object.clone(),
                relation: "public.accounts".into(),
                category: None,
                migration: migration.clone(),
                field: "definition",
                migration_value: fixture.trigger_migration_value.into(),
                catalog_value: fixture.trigger_catalog_value.into(),
            },
            CatalogConflict {
                object: "column:public.accounts.id".into(),
                relation: "public.accounts".into(),
                category: None,
                migration,
                field: "nullable",
                migration_value: false.into(),
                catalog_value: true.into(),
            },
        ],
        ConflictSeverity::Error,
    );
    let (warnings, errors) = reports.finish();
    assert_eq!(
        warnings,
        [
            r#"PostgreSQL catalog conflict trigger:public.accounts."audit\ntrail" (definition), 01_account\nchanges.sql:7: migration value [redacted], catalog value [redacted] (allowed: Managed externally\r\nVerified\u{1b}[2J)"#,
            r#"Stale postgresCatalog.allow entry for column:public.accounts."stale\u{202e}entry""#,
        ]
    );
    assert_eq!(
        errors,
        [
            r#"Error: PostgreSQL catalog conflict column:public.accounts.id (nullable), 01_account\nchanges.sql:7: migration value false, catalog value true"#
        ]
    );
}

#[test]
fn invalid_and_duplicate_catalog_allowances_are_rejected() {
    let root = supplement_root();
    let path = RepoPath::parse("invalid-allowances.json")
        .unwrap()
        .to_os_path(&root);
    let entries: Vec<Vec<ConflictAllowance>> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (entries, expected) in entries
        .iter()
        .zip(["non-empty reason", "duplicate postgresCatalog.allow"])
    {
        assert!(Reports::new(entries)
            .err()
            .unwrap()
            .to_string()
            .contains(expected));
    }
}
