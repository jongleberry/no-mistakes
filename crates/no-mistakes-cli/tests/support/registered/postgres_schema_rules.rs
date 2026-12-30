use crate::check_runner;
use crate::codebase::postgres::prepare_rule_sql_facts;
use crate::codebase::rules::rule_set::PostgresFilesystemRequest;
use crate::codebase::rules::{self, RuleFinding};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::{load_v2_config, NoMistakesConfig};
use crate::test_support::rule_fixture_root;
use anyhow::Result;
use no_mistakes_register_postgres as pg_rules;
use serde_json::Value;
use std::path::{Path, PathBuf};

type Check = fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>;

const SCHEMA_CHECKS: &[(&str, Check)] = &[
    (
        "postgres-status-with-lifecycle-timestamps",
        pg_rules::postgres_status_with_lifecycle_timestamps::check_with_files,
    ),
    (
        "postgres-array-columns",
        pg_rules::postgres_array_columns::check_with_files,
    ),
    (
        "postgres-finite-text-columns",
        pg_rules::postgres_finite_text_columns::check_with_files,
    ),
    (
        "postgres-table-shape",
        pg_rules::postgres_table_shape::check_with_files,
    ),
    (
        "postgres-redundant-index",
        pg_rules::postgres_redundant_index::check_with_files,
    ),
    (
        "postgres-duplicate-function-body",
        pg_rules::postgres_duplicate_function_body::check_with_files,
    ),
    (
        "postgres-fk-index",
        pg_rules::postgres_fk_index::check_with_files,
    ),
    (
        "postgres-no-add-column",
        pg_rules::postgres_no_add_column::check_with_files,
    ),
    (
        "postgres-require-fk-on-delete",
        pg_rules::postgres_require_fk_on_delete::check_with_files,
    ),
    (
        "postgres-column-requires-trigger",
        pg_rules::postgres_column_requires_trigger::check_with_files,
    ),
    (
        "postgres-column-check-constraints",
        pg_rules::postgres_column_check_constraints::check_with_files,
    ),
    (
        "postgres-polymorphic-target",
        pg_rules::postgres_polymorphic_target::check_with_files,
    ),
    (
        "postgres-relational-storage",
        pg_rules::postgres_relational_storage::check_with_files,
    ),
    (
        "postgres-required-comments",
        pg_rules::postgres_required_comments::check_with_files,
    ),
    (
        "postgres-column-naming",
        pg_rules::postgres_column_naming::check_with_files,
    ),
];

fn fixture(path: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

#[test]
fn standalone_schema_rules_match_prepared_check_reports_on_saved_counterexamples() {
    for &(rule, check) in SCHEMA_CHECKS {
        let root = normalize_path(&rule_fixture_root(rule).join("fail"));
        let config_path = root.join(".no-mistakes.yml");
        let config = load_v2_config(&root, Some(&config_path)).unwrap();
        let files = discover_files(&root, &config.filesystem.skip_directories);
        assert!(!files.is_empty(), "{rule}");
        let mut actual = check(&root, &config, &files).unwrap();
        rules::suppression::suppress_rule_findings_with_sources(
            &root,
            &mut actual,
            &rules::source_store_for_files(&files),
        );
        let actual: Vec<Value> = actual
            .into_iter()
            .filter(|finding| finding.rule == rule)
            .map(|finding| serde_json::to_value(finding).unwrap())
            .collect();
        assert!(
            !actual.is_empty(),
            "{rule} counterexample must still report"
        );
        let prepared =
            check_runner::run_all_with_evidence(root, Some(config_path), None, false, false)
                .unwrap();
        let report = check_runner::json_value(&prepared);
        let expected: Vec<Value> = report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .chain(report["advisories"].as_array().unwrap())
            .filter(|finding| finding["rule"] == rule)
            .cloned()
            .collect();
        assert_eq!(actual, expected, "{rule}");
    }
}

#[test]
fn standalone_schema_entrypoints_reject_invalid_rule_include_globs() {
    let mut failures = Vec::new();
    for &(rule, check) in SCHEMA_CHECKS {
        let root = normalize_path(&rule_fixture_root(rule).join("fail"));
        let mut config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        config
            .rules
            .iter_mut()
            .find(|item| item.rule == rule)
            .unwrap()
            .include = vec!["[".into()];
        let files = discover_files(&root, &config.filesystem.skip_directories);
        assert!(!files.is_empty(), "{rule}");
        match check(&root, &config, &files) {
            Err(error) if format!("{error:#}").contains("glob") => {}
            Err(error) => failures.push(format!("{rule}: unrelated error {error:#}")),
            Ok(findings) => failures.push(format!(
                "{rule}: accepted invalid include and returned {} findings",
                findings.len()
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn standalone_schema_entrypoints_reject_malformed_options_instead_of_using_defaults() {
    let mut failures = Vec::new();
    for &(rule, check) in SCHEMA_CHECKS {
        let root = normalize_path(&rule_fixture_root(rule).join("fail"));
        let mut config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        config
            .rules
            .iter_mut()
            .find(|item| item.rule == rule)
            .unwrap()
            .options = no_mistakes_rule_kernel::config::rules::RuleOptions::new(false).unwrap();
        let files = discover_files(&root, &config.filesystem.skip_directories);
        assert!(!files.is_empty(), "{rule}");
        match check(&root, &config, &files) {
            Err(error) if format!("{error:#}").contains(rule) => {}
            Err(error) => failures.push(format!(
                "{rule}: error did not identify the rule: {error:#}"
            )),
            Ok(findings) => failures.push(format!(
                "{rule}: accepted malformed options and returned {} findings",
                findings.len()
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn standalone_migration_check_honors_unanalyzable_policy() {
    let root =
        normalize_path(&rule_fixture_root("postgres-lock-written-rows-only").join("schema-replay"));
    for (options, incomplete_file) in [
        ("opaque.yml", None),
        ("opaque-ignore.yml", None),
        ("opaque-report.yml", Some("unknown.sql:1")),
        ("unrelated-index-gap.yml", None),
        ("conditional-routine.yml", Some("conditional-routine.sql:")),
        ("scoped-and-restored-routines.yml", None),
    ] {
        let config = load_v2_config(&root, Some(&root.join(options))).unwrap();
        let files = discover_files(&root, &config.filesystem.skip_directories);
        let checked =
            pg_rules::postgres_duplicate_function_body::check_with_files(&root, &config, &files);
        if let Some(file) = incomplete_file {
            let error = format!(
                "{:#}",
                checked.expect_err("report must fail on opaque evidence")
            );
            assert!(error.contains(file), "{error}");
        } else {
            assert!(checked.is_ok(), "{options}: {checked:?}");
        }
    }
}

#[test]
fn standalone_schema_rules_replay_migrations_without_a_saved_catalog() {
    let root =
        normalize_path(&rule_fixture_root("postgres-lock-written-rows-only").join("schema-replay"));
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = discover_files(&root, &config.filesystem.skip_directories);
    let cases: [(Check, &str, usize); 4] = [
        (
            pg_rules::postgres_column_requires_trigger::check_with_files,
            "migrations/01_accounts.sql",
            3,
        ),
        (
            pg_rules::postgres_duplicate_function_body::check_with_files,
            "migrations/01_accounts.sql",
            5,
        ),
        (
            pg_rules::postgres_materialized_view_shape::check_with_files,
            "migrations/01_accounts.sql",
            18,
        ),
        (
            |root, config, files| {
                let sources = rules::source_store_for_files(files);
                (pg_rules::RULES.run_filesystem)(PostgresFilesystemRequest {
                    rule_id: rules::POSTGRES_LOCK_WRITTEN_ROWS_ONLY,
                    root,
                    config,
                    files,
                    sources: &sources,
                    facts: None,
                    import_scope: None,
                    defer_suppression: false,
                })
                .unwrap()
            },
            "query.ts",
            11,
        ),
    ];
    for (check, file, line) in cases {
        let findings = check(&root, &config, &files).unwrap();
        assert!(
            findings
                .iter()
                .any(|finding| finding.file == file && finding.line == line),
            "missing finding at {file}:{line}: {findings:?}"
        );
    }
    let shared = rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    for rule in [
        "postgres-column-requires-trigger",
        "postgres-duplicate-function-body",
        "postgres-lock-written-rows-only",
        "postgres-materialized-view-shape",
    ] {
        assert!(
            shared.iter().any(|finding| finding.rule == rule),
            "{rule}: {shared:?}"
        );
    }
}

#[test]
fn standalone_routine_rule_checks_both_definition_projections() {
    let root = fixture("fixtures/postgres/schema-supplement");
    let config = load_v2_config(&root, Some(&root.join("group-b-review.yml"))).unwrap();
    let files = discover_files(&root, &config.filesystem.skip_directories);
    let findings =
        pg_rules::postgres_duplicate_function_body::check_with_files(&root, &config, &files)
            .unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(
        findings
            .iter()
            .all(|finding| finding.message.starts_with("[database] ")),
        "{findings:?}"
    );
    let shared = rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert_eq!(shared, findings);
}

#[test]
fn standalone_and_prepared_dispatch_preserve_key_column_types_findings() {
    let root = fixture("test-cases/rules/postgres-key-column-types/fixture/fail");
    let files = vec![root.join("schema.json")];
    let rule = rules::POSTGRES_KEY_COLUMN_TYPES;
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: rule.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("schemaCatalogPath: schema.json\nallowedTypes: [uuid]")
                .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let sources = rules::source_store_for_files(&files);
    let standalone = (pg_rules::RULES.run_filesystem)(PostgresFilesystemRequest {
        rule_id: rule,
        root: &root,
        config: &config,
        files: &files,
        sources: &sources,
        facts: None,
        import_scope: None,
        defer_suppression: false,
    })
    .unwrap()
    .unwrap();
    assert!(
        standalone.iter().any(|finding| finding.rule == rule
            && finding.file == "schema.json"
            && finding.line > 0),
        "{standalone:#?}"
    );
    let facts = prepare_rule_sql_facts(&root, &files, sources.clone(), &config, &[rule]).unwrap();
    let prepared = (pg_rules::RULES.run_filesystem)(PostgresFilesystemRequest {
        rule_id: rule,
        root: &root,
        config: &config,
        files: &files,
        sources: &sources,
        facts: Some(&facts),
        import_scope: None,
        defer_suppression: false,
    })
    .unwrap()
    .unwrap();
    assert_eq!(prepared, standalone);
}

#[test]
fn standalone_catalog_count_dispatch_matches_prepared_facts() {
    let root = fixture("test-cases/rules/postgres-catalog-counts/fixture");
    let config = load_v2_config(&root, None).unwrap();
    let files = [root.join("schema.sql"), root.join("baseline.json")];
    let sources = rules::source_store_for_files(&files);
    let rule = rules::POSTGRES_CATALOG_COUNTS;
    let standalone = (pg_rules::RULES.run_filesystem)(PostgresFilesystemRequest {
        rule_id: rule,
        root: &root,
        config: &config,
        files: &files,
        sources: &sources,
        facts: None,
        import_scope: None,
        defer_suppression: false,
    })
    .unwrap()
    .unwrap();
    assert_eq!(standalone.len(), 5);
    let prepared = rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert_eq!(standalone, prepared);
}

#[test]
fn leaf_local_keys_do_not_change_other_configured_catalog_findings() {
    let fixture_root = fixture("fixtures/postgres/catalog-logical-scope");
    let run = |name: &str| {
        let copy = crate::test_support::materialize_saved_fixture(&fixture_root.join(name));
        let config = copy.path().join(".no-mistakes.yml");
        rules::run_filesystem_rules(copy.path(), Some(&config)).unwrap()
    };
    let baseline = run("baseline");
    let with_leaf = run("with-local-leaf");
    let unrelated = |findings: &[RuleFinding]| {
        findings
            .iter()
            .filter(|finding| finding.rule != "postgres-key-column-types")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(!unrelated(&baseline).is_empty());
    assert_eq!(unrelated(&baseline), unrelated(&with_leaf));
    for rule in [
        "postgres-conflict-ordering",
        "postgres-lock-ordering",
        "postgres-duplicate-function-body",
        "postgres-explicit-columns",
        "postgres-bounded-statements",
        "postgres-key-column-types",
        "postgres-object-naming",
        "postgres-column-naming",
        "postgres-finite-text-columns",
        "postgres-array-columns",
        "postgres-column-requires-trigger",
        "postgres-required-comments",
        "postgres-table-shape",
        "postgres-status-with-lifecycle-timestamps",
        "postgres-required-predicates",
    ] {
        assert!(
            baseline.iter().any(|finding| finding.rule == rule),
            "missing exercised rule {rule}: {baseline:#?}"
        );
    }
    assert!(
        with_leaf
            .iter()
            .any(|finding| finding.rule == "postgres-key-column-types"
                && finding.message.contains("BadLeaf.BadLeaf_email_fkey")
                && finding.message.contains("text column email")),
        "{with_leaf:#?}"
    );
    assert!(baseline
        .iter()
        .all(|finding| !finding.message.contains("BadLeaf")));
}

#[test]
fn standalone_schema_and_catalog_rules_emit_findings_from_shared_prepared_facts() {
    let root = fixture("fixtures/postgres/identifier-length/standalone-prepared");
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = vec![root.join("schema.sql"), root.join("schema.json")];
    let findings = rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule == "postgres-identifier-length"
                && finding.target.as_deref() == Some("very_long_column_name")),
        "{findings:#?}"
    );
}
