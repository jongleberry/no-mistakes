use super::{check_with_files, RULE_ID};
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

const IDS: &str = "schemaCatalogPath: schema.json\nidKeyPattern: '(^id$|Id$|_id$)'\nkeyColumnMap: {accountId: account_id}\nsqlInclude: ['db/**/*.sql', 'suppress/**/*.sql']\n";

fn fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root("postgres-json-relation-ids"),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn run(yaml: &str, files: &[&str]) -> Vec<RuleFinding> {
    let root = fixture();
    let files = files.iter().map(|file| root.join(file)).collect::<Vec<_>>();
    check_with_files(&root, &config(yaml), &files).unwrap()
}

fn suppress(files: &[&str], mut findings: Vec<RuleFinding>) -> Vec<RuleFinding> {
    let root = fixture();
    let files = files.iter().map(|file| root.join(file)).collect::<Vec<_>>();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
        &root,
        &mut findings,
        &sources,
    );
    findings
}

#[test]
fn stale_fingerprint_allowance_requires_catalog_in_scope() {
    crate::tests::install_for_test();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/unused-allow-other"),
    );
    let config: no_mistakes_core::config::v2::NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(
        &root,
        &config.filesystem.skip_directories,
    );
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    let findings = check_with_files(&root, &config, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn duplicate_keys_are_rejected_by_the_real_config_loader() {
    crate::tests::install_for_test();
    let root = fixture();
    for name in ["no-mistakes.duplicate.yml", "no-mistakes.duplicate.jsonc"] {
        let result = no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(name)));
        let actual = result.unwrap_err().to_string();
        assert!(
            actual.contains("postgres-json-relation-ids option keyColumnMap:"),
            "{actual}"
        );
        assert!(actual.contains("duplicate key accountId"), "{actual}");
    }
}

#[test]
fn executed_embedded_inserts_and_updates_use_physical_source_lines() {
    crate::tests::install_for_test();
    let findings = run(IDS, &["src/query.ts"]);
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert_eq!(
        findings
            .iter()
            .map(|f| (f.file.as_str(), f.line))
            .collect::<Vec<_>>(),
        [("src/query.ts", 3), ("src/query.ts", 5)]
    );
}

#[test]
fn opaque_embedded_statements_are_unread_and_unexecuted_prose_is_ignored() {
    crate::tests::install_for_test();
    let findings = run(IDS, &["src/dynamic.ts"]);
    let unread = findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(
        unread,
        [(2, Some("unanalyzable")), (3, Some("unanalyzable"))]
    );
}

#[test]
fn key_locations_follow_multiline_literals_and_cooked_sources() {
    crate::tests::install_for_test();
    let findings = run(
        IDS,
        &["db/multiline.sql", "src/multiline.ts", "src/origins.ts"],
    );
    let locations = findings
        .iter()
        .map(|f| (f.file.as_str(), f.line))
        .collect::<Vec<_>>();
    assert_eq!(
        locations,
        [
            ("db/multiline.sql", 4),
            ("src/multiline.ts", 5),
            ("src/origins.ts", 3),
            ("src/origins.ts", 5)
        ]
    );
}

#[test]
fn all_three_sql_suppressions_use_the_finding_line() {
    crate::tests::install_for_test();
    let files = [
        "suppress/sql/line.sql",
        "suppress/sql/next-line.sql",
        "suppress/sql/file.sql",
    ];
    let findings = run(IDS, &files);
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(suppress(&files, findings).is_empty());
}

#[test]
fn embedded_suppressions_cover_calls_files_and_multiline_sql_keys() {
    crate::tests::install_for_test();
    let files = [
        "suppress/ts/line.ts",
        "suppress/ts/next-line.ts",
        "suppress/ts/file.ts",
        "suppress/ts/multiline.ts",
    ];
    let findings = run(IDS, &files);
    assert!(suppress(&files, findings).is_empty());
}

#[test]
fn imported_sql_is_attributed_to_the_helper_that_owns_the_literal() {
    crate::tests::install_for_test();
    let files = ["suppress/imports/helper.mts", "suppress/imports/caller.mts"];
    let findings = run(IDS, &files);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "suppress/imports/helper.mts");
    assert_eq!(findings[0].line, 2);
}

#[test]
fn imported_helpers_honor_each_suppression_at_the_physical_origin() {
    crate::tests::install_for_test();
    let files = [
        "suppress/imports/line-helper.mts",
        "suppress/imports/line-caller.mts",
        "suppress/imports/next-helper.mts",
        "suppress/imports/next-caller.mts",
        "suppress/imports/file-helper.mts",
        "suppress/imports/file-caller.mts",
    ];
    let findings = run(IDS, &files);
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(suppress(&files, findings).is_empty());
}

#[test]
fn direct_collector_honors_json_write_demand_for_embedded_calls() {
    crate::tests::install_for_test();
    use crate::postgres::{collect_postgres_facts, EmbeddedSqlOptions, PostgresSchemaOptions};
    use no_mistakes_core::codebase::check_facts::CheckFactPlan;
    let root = fixture();
    let files = [root.join("src/query.ts")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    for requested in [false, true] {
        let facts = collect_postgres_facts(
            &root,
            &sources,
            &files,
            &CheckFactPlan {
                postgres_dml: true,
                postgres_json_writes: requested,
                ..Default::default()
            },
            &PostgresSchemaOptions::default(),
            &EmbeddedSqlOptions::configured("@example/db", &[]),
        )
        .unwrap();
        let lines: Vec<_> = facts
            .statements
            .iter()
            .flat_map(|statement| statement.json_writes.iter().map(|write| write.line))
            .collect();
        assert_eq!(lines, if requested { vec![3, 5, 7] } else { vec![] });
    }
}

#[test]
fn object_query_unknown_explain_is_not_dropped_after_unread_call() {
    crate::tests::install_for_test();
    let findings = run(IDS, &["explain-object-index/dropped.ts"]);
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert_eq!(findings[0].line, 4, "{findings:#?}");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(
        findings[0]
            .message
            .contains("executor SQL could not be resolved"),
        "{findings:#?}"
    );
    assert_eq!(findings[1].line, 6, "{findings:#?}");
    assert_eq!(findings[1].target.as_deref(), Some("unanalyzable"));
    assert!(
        findings[1]
            .message
            .contains("EXPLAIN options could not be statically evaluated"),
        "{findings:#?}"
    );
}

#[test]
fn unread_object_query_unknown_explain_is_not_reported_twice_after_resolved_call() {
    crate::tests::install_for_test();
    let findings = run(IDS, &["explain-object-index/duplicate.ts"]);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].line, 5, "{findings:#?}");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(
        findings[0]
            .message
            .contains("executor SQL could not be resolved"),
        "{findings:#?}"
    );
}
