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

#[test]
fn temporary_shadow_does_not_turn_uncertain_comments_into_missing_comments() {
    use no_mistakes_postgres_engine::{
        catalog::supplement::migration_shape_projection, SchemaState,
    };
    use no_mistakes_postgres_sql::extract_migration_facts;
    let base = extract_migration_facts(include_str!(
        "../../../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp/base.sql"
    ));
    let direct = include_str!("../../../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp/direct.sql");
    let dynamic = include_str!("../../../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp/execute.sql");
    let explicit = include_str!("../../../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp/explicit.sql");
    let options: Options =
        serde_yaml::from_str("schemaCatalogPath: schema.json\nobjects: [table, column]\n").unwrap();
    let compiled = compile_options(&options).unwrap();
    for (file, sql, schema, known, missing) in [
        ("direct.sql", direct, "public", false, 0),
        ("execute.sql", dynamic, "public", false, 0),
        ("explicit.sql", explicit, "public", true, 0),
        ("direct.sql", direct, "tenant", true, 2),
        ("execute.sql", dynamic, "tenant", true, 2),
    ] {
        let statements = extract_migration_facts(sql);
        let state = SchemaState::from_named_files(&[("base.sql", &base), (file, &statements)]);
        let catalog = migration_shape_projection(&state, Some(schema), None).unwrap();
        assert_eq!(catalog.shape_relation_comment_known("items"), known);
        assert_eq!(catalog.shape_column_comment_known("items", "id"), known);
        let findings = evaluate(&compiled, &catalog).findings;
        assert_eq!(findings.len(), missing, "{file} {schema}: {findings:?}");
    }
}
