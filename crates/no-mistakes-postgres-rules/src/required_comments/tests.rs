use super::*;
use no_mistakes_postgres_engine::SchemaCatalog;
use std::path::PathBuf;

#[test]
fn option_errors_name_the_field() {
    let cases = [
        ("objects: [table]\n", "option schemaCatalogPath: required"),
        (
            "schemaCatalogPath: schema.json\nobjects: []\n",
            "option objects: must not be empty",
        ),
        (
            "schemaCatalogPath: schema.json\nobjects: [relation]\n",
            "option objects: unknown value relation",
        ),
        (
            "schemaCatalogPath: schema.json\nobjects: [table, table]\n",
            "option objects: duplicate entry table",
        ),
        (
            "schemaCatalogPath: schema.json\ncolumnNamePatterns: ['(']\n",
            "option columnNamePatterns: invalid regex (:",
        ),
        (
            "schemaCatalogPath: schema.json\nexemptColumnNamePatterns: ['(']\n",
            "option exemptColumnNamePatterns: invalid regex (:",
        ),
        (
            "schemaCatalogPath: schema.json\nminLength: 0\n",
            "option minLength: must be at least 1",
        ),
        (
            "schemaCatalogPath: schema.json\nminLength: -3\n",
            "option minLength: must be at least 1",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: ' '\n",
            "option allow: entry table:orders needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: nope\n    reason: because\n",
            "option allow: invalid object ref nope",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: one\n  - object: table:orders\n    reason: two\n",
            "option allow: duplicate entry table:orders",
        ),
    ];
    for (raw, expected) in cases {
        let options: Options = serde_yaml::from_str(raw).unwrap();
        let error = compile_options(&options).err().unwrap();
        assert!(
            error.to_string().contains(expected),
            "{expected} not in {error}"
        );
    }
}

#[test]
fn evaluation_tracks_overlapping_and_unused_exempt_column_patterns() {
    let catalog_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/required-comments/schema.json");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(catalog_path).unwrap()).unwrap();
    let options: Options = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nobjects: [column]\nexemptColumnNamePatterns: [^vendor_, _id$, ^never_matches$]\n",
    )
    .unwrap();
    let compiled = compile_options(&options).unwrap();
    let evaluation = evaluate(&compiled, &catalog);
    assert_eq!(
        evaluation.used_exempt_column_name_patterns,
        vec![true, true, false]
    );
    assert!(evaluation
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("column:orders.secret")));
    assert!(evaluation
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() != Some("column:orders.vendor_id")));
}
