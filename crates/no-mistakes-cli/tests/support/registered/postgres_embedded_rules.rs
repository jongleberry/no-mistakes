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

const EMBEDDED_CHECKS: &[(&str, Check)] = &[
    (
        "postgres-generated-column-predicates",
        pg_rules::postgres_generated_column_predicates::check_with_files,
    ),
    (
        "postgres-lock-ordering",
        pg_rules::postgres_lock_ordering::check_with_files,
    ),
    (
        "postgres-no-offset",
        pg_rules::postgres_no_offset::check_with_files,
    ),
    (
        "postgres-required-predicates",
        pg_rules::postgres_required_predicates::check_with_files,
    ),
    (
        "postgres-sql-shape-policy",
        pg_rules::postgres_sql_shape_policy::check_with_files,
    ),
    (
        "postgres-explicit-columns",
        pg_rules::postgres_explicit_columns::check_with_files,
    ),
    (
        "postgres-require-query-annotation",
        pg_rules::postgres_require_query_annotation::check_with_files,
    ),
];

fn fixture(path: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

fn fixture_options(yaml: &str) -> serde_yaml::Value {
    let mut options: serde_yaml::Value = serde_yaml::from_str(yaml).expect("parse fixture options");
    if options.is_null() {
        options = serde_yaml::Value::Mapping(Default::default());
    }
    let map = options.as_mapping_mut().expect("fixture options mapping");
    map.entry(serde_yaml::Value::String("importSpecifier".into()))
        .or_insert_with(|| serde_yaml::Value::String("@example/db".into()));
    options
}

#[test]
fn standalone_embedded_sql_rules_match_prepared_check_reports_on_saved_counterexamples() {
    for &(rule, check) in EMBEDDED_CHECKS {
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
fn standalone_embedded_sql_entrypoints_reject_invalid_rule_include_globs() {
    let mut failures = Vec::new();
    for &(rule, check) in EMBEDDED_CHECKS {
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
fn standalone_embedded_sql_entrypoints_reject_malformed_options_instead_of_using_defaults() {
    let mut failures = Vec::new();
    for &(rule, check) in EMBEDDED_CHECKS {
        let root = normalize_path(&rule_fixture_root(rule).join("fail"));
        let mut config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        config
            .rules
            .iter_mut()
            .find(|item| item.rule == rule)
            .unwrap()
            .options = serde_yaml::Value::Bool(false);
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
fn standalone_and_prepared_dispatch_preserve_real_embedded_postgres_findings() {
    for (rule, location, options, paths, expected_file) in [
        (rules::POSTGRES_LOCK_WRITTEN_ROWS_ONLY,
         "test-cases/rules/postgres-lock-written-rows-only/fixture/row-unwritten",
         "importSpecifier: '@example/db'\nexecutorFactoryNames: [beginTransaction]\nexecutorTypeNames: [TransactionQuery]\nchecks: {row-lock-unwritten-relation: fail}",
         vec!["src/query.ts"], "src/query.ts"),
        (rules::POSTGRES_NO_GENERATED_COLUMN_WRITES,
         "test-cases/rules/postgres-no-generated-column-writes/unit-fixture/do-write-lines",
         "sqlInclude: [schema.sql]", vec!["schema.sql", "writes.sql"], "writes.sql"),
        (rules::POSTGRES_NO_TRANSFORMED_UUID_PREDICATES,
         "test-cases/rules/postgres-no-transformed-uuid-predicates/fixture",
         "schemaCatalogPath: schema.json\nimportSpecifier: db\nexecutorNames: [query]",
         vec!["embedded.ts", "schema.json"], "embedded.ts"),
        (rules::POSTGRES_REQUIRE_QUERY_ANNOTATION,
         "test-cases/rules/postgres-require-query-annotation/fixture/fail",
         "importSpecifier: '@example/db'", vec!["src/query.ts"], "src/query.ts"),
        (rules::POSTGRES_GENERATED_COLUMN_PREDICATES,
         "test-cases/rules/postgres-generated-column-predicates/fixture/fail",
         "sqlInclude: ['sql/**/*.sql']",
         vec!["sql/schema.sql", "sql/where.sql"], "sql/where.sql"),
        (rules::POSTGRES_GROUPING_NOT_AGGREGATION,
         "test-cases/rules/postgres-grouping-not-aggregation/fixture",
         "schemaCatalogPath: schema.json\nsqlInclude: ['review/raw/**/*.sql']",
         vec!["schema.json", "review/raw/review-controls.sql"], "review/raw/review-controls.sql"),
        (rules::POSTGRES_LOCK_ORDERING,
         "test-cases/rules/postgres-lock-ordering/fixture/fail-multi-target",
         "{}", vec!["src/lock.ts"], "src/lock.ts"),
    ] {
        let root = fixture(location);
        let files = paths.iter().map(|path| root.join(path)).collect::<Vec<_>>();
        assert!(files.iter().all(|path| path.is_file()), "{files:?}");
        let config = NoMistakesConfig {
            rules: vec![RuleDef {
                rule: rule.into(),
                scope: Some(RuleScope::Repository),
                options: fixture_options(options),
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
                && finding.file == expected_file
                && finding.line > 0),
            "{rule}: {standalone:#?}"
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
        assert_eq!(prepared, standalone, "{rule}");
    }
}

#[test]
fn mutation_table_arms_and_recursive_forward_aliases_feed_shared_physical_relation_rules() {
    let rule = |name: &str, options: &str| RuleDef {
        rule: name.into(),
        scope: Some(RuleScope::Repository),
        options: fixture_options(options),
        ..Default::default()
    };

    let root = rule_fixture_root("postgres-explicit-columns").join("mutation-table");
    let files = [root.join("sql/mutations.sql"), root.join("schema.json")];
    let config = NoMistakesConfig {
        rules: vec![
            rule(
                rules::POSTGRES_EXPLICIT_COLUMNS,
                "sqlInclude: ['sql/mutations.sql']\nschemaCatalogPath: schema.json\nrelations: [public.topics]",
            ),
            rule(
                rules::POSTGRES_REQUIRED_PREDICATES,
                "sqlInclude: ['sql/mutations.sql']\nrelations: [{table: public.topics, requireColumns: [id]}]",
            ),
        ],
        ..Default::default()
    };
    let explicit =
        pg_rules::postgres_explicit_columns::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(
        explicit.iter().map(|f| f.line).collect::<Vec<_>>(),
        [4, 5, 6, 7]
    );
    let required =
        pg_rules::postgres_required_predicates::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(
        required.iter().map(|f| f.line).collect::<Vec<_>>(),
        [2, 4, 5, 6, 7, 11]
    );

    let root = rule_fixture_root("postgres-explicit-columns").join("recursive-forward");
    let files = [root.join("sql/forward.sql"), root.join("schema.json")];
    let config = NoMistakesConfig {
        rules: vec![
            rule(
                rules::POSTGRES_EXPLICIT_COLUMNS,
                "sqlInclude: ['sql/forward.sql']\nschemaCatalogPath: schema.json\nrelations: [later_cte, public.later_cte]",
            ),
            rule(
                rules::POSTGRES_REQUIRED_PREDICATES,
                "sqlInclude: ['sql/forward.sql']\nrelations: [{table: later_cte, requireColumns: [id]}]",
            ),
        ],
        ..Default::default()
    };
    for findings in [
        pg_rules::postgres_explicit_columns::check_with_files(&root, &config, &files).unwrap(),
        pg_rules::postgres_required_predicates::check_with_files(&root, &config, &files).unwrap(),
    ] {
        assert_eq!(
            findings.iter().map(|f| f.line).collect::<Vec<_>>(),
            [4, 5],
            "{findings:?}"
        );
    }
}

#[test]
fn sql_scope_check_json_emits_postgres_no_offset_finding() {
    let saved = crate::test_support::materialize_saved_fixture(&fixture(
        "test-cases/check-facts/sql-support-scope/fixture",
    ));
    let root = normalize_path(saved.path());
    let report: Value = serde_json::from_str(
        &crate::test_support::check_json(
            serde_json::json!({ "root": root, "config": ".no-mistakes.yml" }),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] == "postgres-no-offset")
            .count(),
        1,
        "{report}"
    );
}

#[test]
fn sql_record_list_check_json_emits_postgres_required_predicates_finding() {
    let saved = crate::test_support::materialize_saved_fixture(&fixture(
        "test-cases/check-facts/sql-record-list/fixture",
    ));
    let root = normalize_path(saved.path());
    let report: Value = serde_json::from_str(
        &crate::test_support::check_json(
            serde_json::json!({ "root": root, "config": ".no-mistakes.yml" }),
        )
        .unwrap(),
    )
    .unwrap();
    let findings: Vec<&Value> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == "postgres-required-predicates")
        .collect();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "src/lookup.mts", "{report}");
}

#[test]
fn helper_tracing_reachability_check_json_emits_postgres_require_query_annotation_finding() {
    let saved = crate::test_support::materialize_saved_fixture(
        &rule_fixture_root("postgres-require-query-annotation").join("helper-tracing-reachability"),
    );
    let root = normalize_path(saved.path());
    let report: Value = serde_json::from_str(
        &crate::test_support::check_json(
            serde_json::json!({ "root": root, "config": ".no-mistakes.yml" }),
        )
        .unwrap(),
    )
    .unwrap();
    let findings: Vec<&Value> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == "postgres-require-query-annotation")
        .collect();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "src/helper.mts", "{report}");
    assert_eq!(findings[0]["line"], 3, "{report}");
}

#[test]
fn optional_fact_adapter_prepares_postgres_diagnostics_once() {
    let saved = rule_fixture_root("postgres-require-query-annotation").join("undeclared-executors");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path();
    let files = vec![root.join("query.mts")];
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, &files);
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "postgres-require-query-annotation".into(),
        scope: Some(RuleScope::Repository),
        options: fixture_options("importSpecifier: '@example/db'\nexecutorTypeNames: [Executor]"),
        ..Default::default()
    });
    let reference_sources = snapshot.source_store_for(root);
    let facts = prepare_rule_sql_facts(
        root,
        &files,
        reference_sources.clone(),
        &config,
        &["postgres-require-query-annotation"],
    )
    .unwrap();
    let prepared = |sources| rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
        dependency_graph: None,
        session: None,
        snapshot: &snapshot,
        next_config_resolver: None,
        vitest_catalog: None,
        sources,
        workflow_documents: None,
        tsconfig_gate_project_inputs: None,
        config_path: None,
    };
    let expected = rules::run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
        root,
        &config,
        &files,
        prepared(reference_sources),
        Some(&facts),
    )
    .unwrap();
    assert!(expected
        .iter()
        .any(|finding| finding.target.as_deref() == Some("undeclared-executor-type")));
    let sources = snapshot.source_store_for(root);
    no_mistakes_core::ast::begin_parse_count(root);
    let actual = rules::run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
        root,
        &config,
        &files,
        prepared(sources.clone()),
        None,
    )
    .unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(root);
    assert_eq!(actual, expected);
    assert_eq!(counts.get(&files[0]), Some(&1), "{counts:?}");
    assert_eq!(sources.physical_read_count(), 1);
}
