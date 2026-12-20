use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};
use std::path::Path;

#[test]
fn catalog_requirements_follow_application_options() {
    use super::application_requires_schema_catalog as requires;
    let config = NoMistakesConfig::default();
    let root = std::env::current_dir().unwrap();
    let files = [crate::config::resolve(&root, Path::new("src/source.ts"))];
    for (id, options, requires_catalog) in [
        ("postgres-lock-ordering", "{}", false),
        ("postgres-bounded-statements", "{}", false),
        ("postgres-redundant-index", "useSchemaCatalog: true", false),
        (
            "postgres-redundant-index",
            "useSchemaCatalog: true\nschemaCatalogPath: schema.json",
            true,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [disjoint-target-or]\nexecutorNames: []\nschemaCatalogPath: schema.json",
            true,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [count-boolean-expression]\nexecutorNames: []\nschemaCatalogPath: schema.json",
            true,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [count-boolean-expression]\nexecutorNames: []",
            false,
        ),
        (
            "postgres-lock-written-rows-only",
            "schemaCatalogPath: schema.json\nexecutorNames: []",
            true,
        ),
        (
            "postgres-required-predicates",
            "partitionKeys: require",
            false,
        ),
        (
            "postgres-json-relation-ids",
            "keyColumnMap: {items: id}",
            false,
        ),
        (
            "postgres-json-relation-ids",
            "fingerprintNamePattern: '^id$'",
            false,
        ),
        ("postgres-json-relation-ids", "{}", false),
        ("postgres-generated-column-predicates", "{}", false),
        ("postgres-generated-column-predicates", "schemaCatalogPath: schema.json", true),
        ("postgres-generated-column-predicates", "schemaCatalogPaths: [schema.json]", true),
        ("postgres-no-generated-column-writes", "{}", false),
        (
            "postgres-no-generated-column-writes",
            "schemaCatalogPath: schema.json",
            true,
        ),
        (
            "postgres-no-duplicate-keyed-lookups",
            "schemaCatalogPath: '  '",
            false,
        ),
        (
            "postgres-no-duplicate-keyed-lookups",
            "schemaCatalogPath: schema.json",
            true,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [disjoint-target-or]\nexecutorNames: []",
            false,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [not-in-subquery]\nexecutorNames: []",
            false,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: [unknown-shape]\nexecutorNames: []",
            false,
        ),
        (
            "postgres-sql-shape-policy",
            "bannedShapes: invalid\nexecutorNames: []",
            false,
        ),
        (
            "postgres-lock-written-rows-only",
            "schemaCatalogPath: schema.json",
            false,
        ),
        ("postgres-sql-shape-policy", "executorNames: []", false),
    ] {
        let mut rule = RuleDef {
            scope: Some(RuleScope::Repository),
            rule: id.to_owned(),
            options: serde_yaml::from_str(options).unwrap(),
            ..Default::default()
        };
        let actual = requires(&root, &config, &rule, &files);
        assert_eq!(actual, requires_catalog, "{id}: {options}");
        if id == "postgres-lock-written-rows-only" && requires_catalog {
            rule.include = vec!["migrations/**/*.sql".to_owned(), "src/**/*.ts".to_owned()];
            assert!(!requires(&root, &config, &rule, &files));
        }
    }
}

#[test]
fn migration_rule_catalog_selector_follows_selected_supplement() {
    let config = crate::config::v2::NoMistakesConfig::default();
    let mut rule = RuleDef {
        rule: "postgres-materialized-view-shape".into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("sqlInclude: [migrations/*.sql]").unwrap(),
        ..Default::default()
    };
    let requires = |rule: &RuleDef| {
        super::application_requires_schema_catalog(std::path::Path::new("."), &config, rule, &[])
    };
    assert!(!requires(&rule));
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String("schema.json".into());
    assert!(requires(&rule));
    rule.include = vec!["migrations/*.sql".into()];
    assert!(!requires(&rule));
}
