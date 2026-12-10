use super::{
    prepared_facts::{
        check_prepared_schema_rule, check_prepared_sql_rule, run_prepared_file_rule,
        selected_schema_catalog,
    },
    source_access::source_store_for_files,
    PreparedRuleContext,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::schema::{Project, RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use anyhow::anyhow;
use std::path::{Path, PathBuf};

fn options(name: &str) -> serde_yaml::Value {
    let source = match name {
        "parent-catalog.yml" => {
            include_str!(
                "../../../../../../fixtures/postgres-facts/prepared-rules/parent-catalog.yml"
            )
        }
        "low-alias.yml" => {
            include_str!("../../../../../../fixtures/postgres-facts/prepared-rules/low-alias.yml")
        }
        "invalid-include.yml" => {
            include_str!(
                "../../../../../../fixtures/postgres-facts/prepared-rules/invalid-include.yml"
            )
        }
        "empty.yml" => {
            include_str!("../../../../../../fixtures/postgres-facts/prepared-rules/empty.yml")
        }
        _ => unreachable!("saved prepared-rule fixture"),
    };
    serde_yaml::from_str(source).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn rule(id: &str, fixture: &str) -> RuleDef {
    RuleDef {
        rule: id.to_string(),
        options: options(fixture),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    }
}

fn configured(rule: RuleDef) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    }
}

fn detail(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[test]
fn coverage_gap_prepared_rule_errors() {
    let root = Path::new("/repo");
    let files: &[PathBuf] = &[];
    let sources = source_store_for_files(files);
    let facts = CheckFactMap::default();

    let schema = configured(rule("postgres-fk-index", "parent-catalog.yml"));
    let err = check_prepared_schema_rule(
        root,
        &schema,
        files,
        &sources,
        "postgres-fk-index",
        |_, _, _, _, _| panic!("schema scan runs after catalog resolution"),
    )
    .expect_err("parent catalog path");
    assert!(
        detail(err).contains("repository-relative"),
        "schema catalog path must fail before a scan"
    );

    let low = configured(rule("postgres-no-offset", "low-alias.yml"));
    let err = check_prepared_sql_rule(
        root,
        &low,
        files,
        &sources,
        "postgres-no-offset",
        |_, _, _, _, _| panic!("low scan runs after alias validation"),
    )
    .expect_err("low alias");
    assert!(
        detail(err).contains("invalid options.unanalyzableSql"),
        "low effort must reject an unknown unanalyzableSql alias"
    );

    let insert = configured(rule("postgres-idempotent-insert", "invalid-include.yml"));
    let err = check_prepared_sql_rule(
        root,
        &insert,
        files,
        &sources,
        "postgres-idempotent-insert",
        |_, _, _, _, _| Ok(Vec::new()),
    )
    .expect_err("insert glob");
    assert!(
        detail(err).contains("postgres-idempotent-insert include contains invalid glob"),
        "idempotent-insert include is compiled while reporting dropped SQL"
    );

    let columns = configured(rule("postgres-explicit-columns", "invalid-include.yml"));
    let err = check_prepared_sql_rule(
        root,
        &columns,
        files,
        &sources,
        "postgres-explicit-columns",
        |_, _, _, _, _| Ok(Vec::new()),
    )
    .expect_err("executor glob");
    assert!(
        detail(err).contains("postgres-explicit-columns include contains invalid glob"),
        "undeclared-executor scope fails on its own include glob"
    );

    let mut projects = configured(rule("postgres-fk-index", "empty.yml"));
    projects.rules[0].projects = vec!["web".into()];
    projects.projects.insert(
        "web".into(),
        Project {
            include: vec!["[".into()],
            ..Default::default()
        },
    );
    let err = selected_schema_catalog(root, &projects, &projects.rules[0], &facts, "a.ts")
        .expect_err("project glob");
    assert!(
        detail(err).contains("project `web` include contains invalid glob"),
        "schema lookup must reject a project include before reading a catalog"
    );

    let compiled = configured(rule("postgres-fk-index", "empty.yml"));
    let context = PreparedRuleContext::new(root, &compiled, files, &sources, &facts);
    let err = run_prepared_file_rule(
        context,
        "postgres-fk-index",
        |_: &RuleDef| -> anyhow::Result<()> { Err(anyhow!("compile failed")) },
        |_, _, _, _, _| panic!("scan runs after compile"),
    )
    .expect_err("compile");
    assert!(detail(err).contains("compile failed"));

    let mut included = compiled;
    included.rules[0].include = vec!["[".into()];
    let context = PreparedRuleContext::new(root, &included, files, &sources, &facts);
    let err = run_prepared_file_rule(
        context,
        "postgres-fk-index",
        |_| Ok(()),
        |_, _, _, _, _| Ok(Vec::new()),
    )
    .expect_err("rule include");
    assert!(
        detail(err).contains("rule `postgres-fk-index` include contains invalid glob"),
        "file selection must reject the application include"
    );
}

#[test]
fn standalone_migration_check_honors_unanalyzable_policy() {
    use crate::codebase::rules::postgres_duplicate_function_body::check_with_files;

    let root = crate::codebase::ts_resolver::normalize_path(
        &crate::test_support::rule_fixture_root("postgres-lock-written-rows-only")
            .join("schema-replay"),
    );
    for (options, incomplete_file) in [
        ("opaque.yml", None),
        ("opaque-ignore.yml", None),
        ("opaque-report.yml", Some("unknown.sql:1")),
        ("unrelated-index-gap.yml", None),
        ("conditional-routine.yml", Some("conditional-routine.sql:")),
        ("scoped-and-restored-routines.yml", None),
    ] {
        let config = crate::config::v2::load_v2_config(&root, Some(&root.join(options))).unwrap();
        let files =
            crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
        let checked = check_with_files(&root, &config, &files);
        if let Some(file) = incomplete_file {
            let error = detail(checked.expect_err("report must fail on opaque evidence"));
            assert!(error.contains(file), "{error}");
        } else {
            assert!(checked.is_ok(), "{options}: {checked:?}");
        }
    }
}

#[test]
fn standalone_schema_rules_replay_migrations_without_a_saved_catalog() {
    use crate::codebase::rules::{
        postgres_column_requires_trigger, postgres_duplicate_function_body,
        postgres_lock_written_rows_only, postgres_materialized_view_shape,
    };

    let root = crate::codebase::ts_resolver::normalize_path(
        &crate::test_support::rule_fixture_root("postgres-lock-written-rows-only")
            .join("schema-replay"),
    );
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files =
        crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    type Check =
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> anyhow::Result<Vec<super::RuleFinding>>;
    let cases: [(Check, &str, usize); 4] = [
        (
            postgres_column_requires_trigger::check_with_files,
            "migrations/01_accounts.sql",
            3,
        ),
        (
            postgres_duplicate_function_body::check_with_files,
            "migrations/01_accounts.sql",
            5,
        ),
        (
            postgres_materialized_view_shape::check_with_files,
            "migrations/01_accounts.sql",
            18,
        ),
        (
            postgres_lock_written_rows_only::check_with_files,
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
    let shared =
        crate::codebase::rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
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
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/schema-supplement"),
    );
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("group-b-review.yml"))).unwrap();
    let files =
        crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    let findings = crate::codebase::rules::postgres_duplicate_function_body::check_with_files(
        &root, &config, &files,
    )
    .unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(
        findings
            .iter()
            .all(|finding| finding.message.starts_with("[database] ")),
        "{findings:?}"
    );
    let shared =
        crate::codebase::rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert_eq!(shared, findings);
}
