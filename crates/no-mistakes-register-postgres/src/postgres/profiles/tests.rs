include!("tests/profiles_options.rs");
include!("tests/profiles_catalog.rs");
include!("tests/profiles_preparation.rs");
include!("tests/profiles_scans.rs");

use std::path::PathBuf;

fn rule(id: &str, options: &str, effort: Option<no_mistakes_core::config::v2::Effort>) -> RuleDef {
    let mut rule = RuleDef {
        rule: id.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(options).unwrap(),
        ..RuleDef::default()
    };
    if let Some(effort) = effort {
        rule.resolved_analysis = Some(no_mistakes_core::config::v2::EffectiveRuleAnalysis {
            effort,
            ..no_mistakes_core::config::v2::EffectiveRuleAnalysis::default()
        });
    }
    rule
}

fn ask(rule: &RuleDef, files: &[PathBuf]) -> bool {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    has_query_input(
        &root,
        &no_mistakes_core::config::v2::NoMistakesConfig::default(),
        rule,
        files,
    )
    .unwrap()
}

#[test]
fn postgres_rust_sqlx_query_input_counts_only_proved_rust_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let rust = root.join("queries.rs");
    let source = root.join("page.ts");
    let sql = root.join("schema.sql");
    let sqlx = "importSpecifier: sqlx\nexecutorNames: [query]\n";
    let sql_only = "executorNames: []\n";

    for id in [
        "postgres-sql-statement-policy",
        "postgres-required-predicates",
    ] {
        let files = std::slice::from_ref(&rust);
        assert!(ask(&rule(id, sqlx, None), files));
        assert!(!ask(
            &rule(id, sqlx, Some(no_mistakes_core::config::v2::Effort::Low)),
            files
        ));
        assert!(!ask(&rule(id, sql_only, None), files));
        assert!(!ask(
            &rule(id, "importSpecifier: psycopg\nexecutorNames: [query]", None),
            files
        ));
    }
    assert!(ask(&rule("postgres-table-shape", "{}", None), &[]));
    assert!(ask(
        &rule("postgres-lock-written-rows-only", "{}", None),
        &[]
    ));
    assert!(!ask(
        &rule("postgres-require-query-annotation", sqlx, None),
        &[]
    ));
    assert!(ask(
        &rule("postgres-no-generated-column-writes", sqlx, None),
        std::slice::from_ref(&sql)
    ));
    assert!(ask(
        &rule(
            "postgres-bounded-statements",
            "importSpecifier: sqlx\nexecutorNames: [query]\nsqlInclude: ['**/*.sql']\ninclude: []\n",
            None
        ),
        std::slice::from_ref(&sql)
    ));
    assert!(ask(
        &rule(
            "postgres-grouping-not-aggregation",
            "importSpecifier: sqlx\nexecutorNames: [query]\nsqlInclude: ['**/*.sql']\nexclude: []\n",
            None
        ),
        std::slice::from_ref(&sql)
    ));
    assert!(!ask(
        &rule("postgres-require-query-annotation", sql_only, None),
        std::slice::from_ref(&rust)
    ));
    assert!(!ask(
        &rule(
            "postgres-require-query-annotation",
            sqlx,
            Some(no_mistakes_core::config::v2::Effort::Low)
        ),
        std::slice::from_ref(&rust)
    ));
    assert!(ask(
        &rule("postgres-require-query-annotation", sqlx, None),
        std::slice::from_ref(&rust)
    ));
    assert!(ask(
        &rule("postgres-require-query-annotation", sqlx, None),
        &[source]
    ));
}

mod identifier_assertions;
