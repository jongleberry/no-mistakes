use super::*;
use crate::config::v2::schema::{RuleDef, RuleScope};

fn fixture(path: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

fn configuration(rule: &str, options: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: rule.into(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(options),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn standalone_and_prepared_dispatch_preserve_real_postgres_findings() {
    let (rule, location, options, paths, expected_file) = (
        POSTGRES_NO_TRANSFORMED_UUID_PREDICATES,
        "test-cases/rules/postgres-no-transformed-uuid-predicates/fixture",
        "schemaCatalogPath: schema.json\nimportSpecifier: db\nexecutorNames: [query]",
        vec!["embedded.ts", "schema.json"],
        "embedded.ts",
    );
    let root = fixture(location);
    let files = paths.iter().map(|path| root.join(path)).collect::<Vec<_>>();
    assert!(files.iter().all(|path| path.is_file()), "{files:?}");
    let config = configuration(rule, options);
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let standalone = run(rule, &root, &config, &files, &sources, None, None)
        .unwrap()
        .unwrap();
    assert!(
        standalone.iter().any(|finding| finding.rule == rule
            && finding.file == expected_file
            && finding.line > 0),
        "{rule}: {standalone:#?}"
    );
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &files,
        sources.clone(),
        &config,
        &[rule],
    )
    .unwrap();
    let prepared = run(rule, &root, &config, &files, &sources, Some(&facts), None)
        .unwrap()
        .unwrap();
    assert_eq!(prepared, standalone, "{rule}");
}
