use super::*;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explicit-columns/fixture")
            .join(name),
    )
}

pub(super) fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn prepared_catalog_errors_when_the_fact_entry_is_broken_or_missing() {
    let root = fixture("edges");
    let sql = root.join("sql/qualified.sql");
    let sources = super::super::source_store_for_files(&[root.join("schema.json"), sql.clone()]);
    let mut broken = CheckFactMap::default();
    broken.postgres_catalogs_mut().insert(
        "missing/schema.json".to_string(),
        Err(Arc::new(anyhow::anyhow!("catalog broke"))),
    );
    let yaml = "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: missing/schema.json\n";
    let error = check_with_files_sources_and_facts(
        &root,
        &config_yaml(yaml),
        std::slice::from_ref(&sql),
        &sources,
        &broken,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("catalog broke"), "{error}");
    let missing = check_with_files_sources_and_facts(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: schema.json\nrelations: [accounts]\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
        &CheckFactMap::default(),
    )
    .unwrap_err();
    assert!(missing
        .to_string()
        .contains("prepared schema catalog is missing"));
}

#[test]
fn invalid_include_glob_is_a_config_error() {
    let root = fixture("edges");
    let error = check_with_files(
        &root,
        &config_yaml("schemaCatalogPath: schema.json\ninclude: ['[']\n"),
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("invalid glob"), "{error}");
}

#[test]
fn standalone_version_dependent_width_records_advice() {
    let root = fixture("edges");
    let files = vec![root.join("schema.json"), root.join("sql/builtin-width.sql")];
    let config = config_yaml("schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']\nmaxColumns: 33\nunanalyzableSql: advise\n");
    let sources = super::super::source_store_for_files(&files);
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &files,
        sources.clone(),
        &config,
        &[RULE_ID],
    )
    .unwrap();
    let findings =
        check_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
    let verdicts = facts.sql_verdicts();
    assert!(
        verdicts.iter().any(|v| v.subcheck == "select-star"
            && v.residual_reasons
                .iter()
                .any(|r| r.contains("unknown-relation-width"))),
        "{verdicts:#?}"
    );
}

#[test]
fn standalone_version_dependent_width_obeys_fail_and_ignore() {
    let root = fixture("edges");
    let files = vec![root.join("schema.json"), root.join("sql/builtin-width.sql")];
    for (policy, expected) in [("fail", 1), ("ignore", 0)] {
        let config = config_yaml(&format!("schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']\nmaxColumns: 33\nunanalyzableSql: {policy}\n"));
        let findings = check_with_files(&root, &config, &files).unwrap();
        assert_eq!(findings.len(), expected, "{policy}: {findings:#?}");
    }
}

#[test]
fn standalone_returning_version_dependent_width_obeys_fail_policy() {
    let root = fixture("edges");
    let files = vec![
        root.join("schema.json"),
        root.join("sql/builtin-returning-width.sql"),
    ];
    let config = config_yaml("schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']\nmaxColumns: 33\nunanalyzableSql: fail\n");
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    let finding = &findings[0];
    assert_eq!(finding.file, "sql/builtin-returning-width.sql");
    assert_eq!(finding.line, 1);
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(
        finding
            .message
            .contains("unknown-relation-width: RETURNING *"),
        "{finding:#?}"
    );
}

#[test]
fn recovered_executor_version_dependent_width_obeys_fail_advise_and_ignore() {
    let root = fixture("system-width");
    let files = vec![root.join("schema.json"), root.join("queries.mts")];
    for (policy, expected_findings, expected_pg_class_advisories) in [
        ("fail", 3, 1),
        ("advise", 0, 2),
        ("ignore", 0, 1),
    ] {
        let config = config_yaml(&format!(
            "importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: {policy}\n"
        ));
        let sources = super::super::source_store_for_files(&files);
        let mut facts = crate::codebase::postgres::prepare_rule_sql_facts(
            &root,
            &files,
            sources.clone(),
            &config,
            &[RULE_ID],
        )
        .unwrap();
        facts.enable_sql_verdicts();
        let findings =
            check_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();
        assert_eq!(findings.len(), expected_findings, "{policy}: {findings:#?}");
        if policy == "fail" {
            assert!(
                findings.iter().any(|finding| {
                    finding.file == "queries.mts"
                        && finding.line == 3
                        && finding.target.as_deref() == Some("unanalyzable")
                        && finding
                            .message
                            .contains("unknown-relation-width: SELECT *")
                }),
                "{findings:#?}"
            );
        }
        let advisories = facts
            .sql_verdicts()
            .into_iter()
            .filter(|verdict| {
                verdict.advisory
                    && verdict
                        .residual_reasons
                        .iter()
                        .any(|reason| reason.contains("unknown-relation-width"))
            })
            .count();
        assert_eq!(advisories, expected_pg_class_advisories, "{policy}");
    }
}
