use super::check_with_files;
use super::shape_tests::{config_yaml, fixture};

#[test]
fn updated_at_sweep_validates_columns_and_custom_column_names() {
    let root = fixture("updated-at-sweep");
    let files = [root.join("sweeps/jobs.sql")];

    let empty_col = config_yaml(
        "sqlInclude: ['sweeps/**/*.sql']\nschemaCatalogPath: schema.json\nbannedShapes: [updated-at-sweep]\nshapeOptions:\n  updatedAtSweep:\n    columns: ['   ']",
    );
    let msg = check_with_files(&root, &empty_col, &files).unwrap_err();
    assert!(msg.to_string().contains("empty string"), "{msg}");

    let unknown_shape_key = config_yaml(
        "sqlInclude: ['sweeps/**/*.sql']\nschemaCatalogPath: schema.json\nbannedShapes: [updated-at-sweep]\nshapeOptions:\n  updatedAtSweep:\n    unknownKey: true",
    );
    assert!(check_with_files(&root, &unknown_shape_key, &files).is_err());

    let custom_nomatch = config_yaml(
        "sqlInclude: ['sweeps/**/*.sql']\nschemaCatalogPath: schema.json\nbannedShapes: [updated-at-sweep]\nshapeOptions:\n  updatedAtSweep:\n    columns: [modified_at]",
    );
    let findings = check_with_files(&root, &custom_nomatch, &files).unwrap();
    assert!(
        findings
            .iter()
            .all(|f| f.rule == "postgres-sql-shape-policy" && !f.message.contains("updated_at")),
        "{findings:#?}"
    );

    let err_missing_catalog = config_yaml(
        "sqlInclude: ['sweeps/**/*.sql']\nbannedShapes: [updated-at-sweep]",
    );
    let catalog_err = check_with_files(&root, &err_missing_catalog, &files).unwrap_err();
    assert!(
        catalog_err.to_string().contains("schemaCatalogPath"),
        "{catalog_err}"
    );
}

#[test]
fn bare_from_table_verifies_schema_qualified_column_against_catalog() {
    let root = fixture("updated-at-sweep");
    let config = config_yaml(
        "sqlInclude: ['extra/**/*.sql']\nschemaCatalogPath: schema.json\nbannedShapes: [updated-at-sweep]",
    );
    let files = [root.join("extra/schema-qualified.sql")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    let lines: Vec<_> = findings.iter().map(|f| (f.line, f.target.as_deref())).collect();
    assert_eq!(
        lines,
        vec![(1, Some("updated-at-sweep"))],
        "{findings:#?}"
    );
    assert!(findings[0].message.contains("sweeps orders"), "{findings:#?}");

    let schemaless = config_yaml(
        "sqlInclude: ['extra/**/*.sql']\nschemaCatalogPath: extra/schemaless.json\nbannedShapes: [updated-at-sweep]",
    );
    assert!(
        check_with_files(&root, &schemaless, &files).unwrap().is_empty()
    );
}
