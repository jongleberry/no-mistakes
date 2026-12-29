use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-generated-column-predicates/fixture")
            .join(name),
    )
}

pub(super) fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

include!("tests/prepared_and_suppression.rs");

#[test]
fn native_temporary_tables_are_visible_only_during_their_own_session() {
    let root = fixture("review-followups");
    let files = vec![
        root.join("sql/temp-session.sql"),
        root.join("sql/other-session.sql"),
    ];
    let config = config_yaml("sqlInclude: ['sql/**/*.sql']\nfunctions: [lower]\n");
    let findings = check_with_files(&root, &config, &files).unwrap();
    let actual: Vec<_> = findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
    assert_eq!(
        actual,
        [
            ("sql/temp-session.sql", 2),
            ("sql/temp-session.sql", 3),
            ("sql/temp-session.sql", 6)
        ],
        "{findings:#?}"
    );
}

#[test]
fn temporary_relation_shadows_bare_permanent_columns_only_while_live() {
    let root = fixture("review-followups");
    let files = vec![root.join("sql/temp-shadow.sql")];
    let config = config_yaml("sqlInclude: ['sql/**/*.sql']\nfunctions: [lower]\n");
    let findings = check_with_files(&root, &config, &files).unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 7], "{findings:#?}");
}

#[test]
fn unresolved_search_path_reports_or_advises_on_tracked_column_predicates() {
    let root = fixture("unresolved-search-path");
    let files = vec![root.join("sql/query.sql")];
    let run = |mode: &str| {
        let config = config_yaml(&format!(
            "sqlInclude: ['sql/**/*.sql']\nunanalyzableSql: {mode}\n"
        ));
        let sources = super::super::source_store_for_files(&files);
        let mut facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
            &root,
            &files,
            std::sync::Arc::clone(&sources),
            &config,
            &[RULE_ID],
        )
        .unwrap();
        facts.enable_sql_verdicts();
        let findings =
            check_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();
        let advisories = facts
            .sql_advisories
            .get()
            .map(|sink| sink.lock().unwrap().clone())
            .unwrap_or_default();
        (findings, advisories)
    };

    let (advise_findings, advisories) = run("advise");
    let advise_lines: Vec<_> = advise_findings.iter().map(|f| f.line).collect();
    assert_eq!(advise_lines, [7, 13], "{advise_findings:#?}");
    assert_eq!(advisories.len(), 1, "{advisories:#?}");
    assert!(
        advisories[0]
            .residual_reasons
            .iter()
            .any(|reason| reason.contains("orders") && reason.contains("created_at")),
        "{advisories:#?}"
    );

    let (error_findings, error_advisories) = run("fail");
    let error_lines: Vec<_> = error_findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        error_lines,
        [
            (7, Some("created_at")),
            (11, Some("unanalyzable")),
            (13, Some("created_at")),
        ],
        "{error_findings:#?}"
    );
    assert!(error_advisories.is_empty());

    let (ignore_findings, ignore_advisories) = run("ignore");
    let ignore_lines: Vec<_> = ignore_findings.iter().map(|f| f.line).collect();
    assert_eq!(ignore_lines, [7, 13], "{ignore_findings:#?}");
    assert!(ignore_advisories.is_empty());

    let join_root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-generated-column-predicates/unit-fixture"),
    );
    let join_files = vec![join_root.join("unresolved-search-path-join.sql")];
    let join_config = config_yaml("sqlInclude: ['unresolved-search-path-join.sql']\n");
    let join_findings = check_with_files(&join_root, &join_config, &join_files).unwrap();
    assert!(join_findings.is_empty(), "{join_findings:#?}");
}
