use anyhow::anyhow;
use no_mistakes_core::check::run_root_for_test;
use no_mistakes_core::check_runner::{run_all_with_options, AnalysisOptions};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_supplemental_call_sites, CheckFactMap, CheckFactPlan,
    PlaywrightFactPlan,
};
use no_mistakes_core::codebase::rules::filesystem_dispatch::call_site_facts::prepare_call_site_facts;
use no_mistakes_core::codebase::rules::filesystem_dispatch::execute::PreparedFilesystemRuleInputs;
use no_mistakes_core::codebase::rules::{
    check_prepared_schema_rule, run_filesystem_rules_with_config,
    run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts, run_prepared_file_rule,
    selected_schema_catalog, source_store_for_files, PreparedRuleContext,
};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfigCatalog};
use no_mistakes_core::codebase::ts_source::{
    discover_visible_paths, FileInventory, SourceStore, VisiblePathSnapshot,
};
use no_mistakes_core::config::v2::schema::{Project, RuleDef, RuleScope};
use no_mistakes_core::config::v2::{load_v2_config, NoMistakesConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn cli_check_surfaces_precise_invalid_rule_option_type() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/invalid-rule-options");
    let error = run_root_for_test(root)
        .expect_err("invalid configured rule options must fail the CLI check");
    let message = format!("{error:#}");

    assert!(message.contains(
        "invalid options for rule `postgres-no-add-column` application `strict SQL migrations`"
    ));
    assert!(message.contains("options.sqlInclude"));
    assert!(message.contains("boolean"));
    assert!(message.contains("expected a sequence"));
}

#[test]
fn postgres_offset_rule_reuses_the_requested_prepared_projection() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/no-offset/legacy-single-pass");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);

    let result = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_options(root, None, None, false, false, AnalysisOptions::default()).unwrap()
    };
    let work = observer.snapshot().work;

    assert!(result.rules.is_empty(), "{:#?}", result.rules);
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        Some(&1),
        "the prepared SQL projection parses its host exactly once: {work:#?}"
    );
}

#[test]
fn run_all_surfaces_invalid_rule_option_types() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/invalid-rule-options");

    let error = run_all_with_options(root, None, None, false, false, AnalysisOptions::default())
        .err()
        .expect("invalid configured rule options must fail the check");
    let message = format!("{error:#}");

    assert!(message.contains(
        "invalid options for rule `postgres-no-add-column` application `strict SQL migrations`"
    ));
    assert!(message.contains("options.sqlInclude"));
    assert!(message.contains("boolean"));
    assert!(message.contains("expected a sequence"));
}

#[test]
fn supplemental_sql_evidence_stays_private_and_parses_once() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-catalog-counts/supplemental");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    let paths = discover_visible_paths(&root);
    let calls = root.join("omitted/calls.ts");
    let config = root.join("omitted/vitest.config.ts");
    let unrelated = root.join("omitted/unrelated.ts");
    for playwright in [None, Some(PlaywrightFactPlan::default())] {
        let plan = CheckFactPlan {
            embedded_sql: true,
            embedded_sql_options: vec![
                no_mistakes_register_postgres::postgres::EmbeddedSqlOptions::configured(
                    "@example/db",
                    &[],
                ),
            ],
            vitest_default_exclude_paths: Arc::new([config.clone()].into_iter().collect()),
            ..Default::default()
        };
        no_mistakes_core::ast::begin_parse_count(&root);
        let facts = collect_check_facts_with_supplemental_call_sites(
            &AnalysisSession::disabled(),
            &root,
            (
                vec![root.join("src/run.ts"), root.join("src/part.ts")],
                Vec::new(),
            ),
            vec![calls.clone()],
            plan,
            playwright,
            Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
                &paths,
            )))),
        );
        let counts = no_mistakes_core::ast::finish_parse_count(&root);
        assert_eq!(counts.get(&unrelated), Some(&1), "{counts:?}");
        assert_eq!(counts.get(&root.join("omitted/patterns.ts")), Some(&1));
        assert!(counts.values().all(|&count| count == 1), "{counts:?}");
        assert!(!facts.ts.contains_key(&unrelated));
        assert!(!facts.ts.get(&calls).unwrap().ts.call_sites.is_empty());
        assert!(facts.vitest_exclude_imports.contains_key(&config));
    }
}

#[test]
fn invalid_fact_demands_fail_before_collection() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/identifier-length/standalone-prepared");
    let snapshot = VisiblePathSnapshot::from_paths(&root, &[]);
    for (rule, options, expected) in [
        ("finite-set-consistency", "sets: false", "sets"),
        (
            "production-dependency-declarations",
            "workspaceRoots: 42",
            "workspaceRoots",
        ),
        (
            "postgres-column-requires-trigger",
            "schemaCatalogPath: [schema.json]",
            "schemaCatalogPath",
        ),
        (
            "postgres-identifier-length",
            "sqlInclude: false",
            "sqlInclude",
        ),
        (
            "postgres-identifier-length",
            "sqlInclude: ['[']",
            "invalid sqlInclude",
        ),
        (
            "postgres-lock-ordering",
            "executorNames: write",
            "executorNames",
        ),
    ] {
        let mut config = NoMistakesConfig::default();
        config.rules.push(RuleDef {
            rule: rule.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(options).unwrap(),
            ..RuleDef::default()
        });
        let sources = snapshot.source_store_for(&root);
        let error = prepare_call_site_facts(
            &root,
            &config,
            &sources.inventory().target_file_paths(),
            &sources,
            None,
        )
        .err()
        .expect("invalid demand must not produce partial facts");
        assert!(error.to_string().contains(expected), "{rule}: {error}");
        assert_eq!(sources.physical_read_count(), 0);
    }
}

#[test]
fn supplied_tracked_entrypoint_rejects_invalid_prepared_catalog_options() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: postgres-table-shape\n    scope: repository\n    options:\n      schemaCatalogPath: 42\n",
    )
    .unwrap();
    let error = run_filesystem_rules_with_config(&root, &config, &[]).unwrap_err();
    assert!(error.to_string().contains("schemaCatalogPath"), "{error:#}");
}

#[test]
fn redirect_only_prepared_resolver_rejects_manifest_sql_facts() {
    let source = no_mistakes_core::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let config_path = root.join("spread.yml");
    let config = load_v2_config(root, Some(&config_path)).unwrap();
    let files = vec![root.join("known.ts")];
    let snapshot = VisiblePathSnapshot::new(root);
    let sources = snapshot.source_store_for(root);
    let visible = snapshot.paths_for(root);
    let facts = prepare_call_site_facts(root, &config, &files, &sources, None)
        .unwrap()
        .unwrap();
    let catalog = TsConfigCatalog::from_visible_and_sources(
        root,
        &[root.to_path_buf()],
        visible.as_ref(),
        sources.as_ref(),
    );
    let session = AnalysisSession::new(None);
    let redirect_only =
        no_mistakes_core::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver::new(
            &catalog,
            &files,
            session.as_ref(),
        );

    let error = run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
        root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: Some(&redirect_only),
            vitest_catalog: None,
            sources,
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: Some(&config_path),
        },
        Some(&facts),
    )
    .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("manifest-capable prepared resolver"),
        "{error:#}"
    );
}

#[test]
fn coverage_gap_prepared_rule_errors() {
    let options = |name: &str| {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/prepared-rules")
            .join(name);
        serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let rule = |id: &str, fixture: &str| RuleDef {
        rule: id.to_string(),
        options: options(fixture),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    };
    let configured = |rule: RuleDef| NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    };
    let detail = |error: anyhow::Error| format!("{error:#}");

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
    let err = no_mistakes_register_postgres::check_prepared_sql_rule(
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
    let err = no_mistakes_register_postgres::check_prepared_sql_rule(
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
    let err = no_mistakes_register_postgres::check_prepared_sql_rule(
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
fn migration_rule_catalog_selector_follows_selected_supplement() {
    let config = NoMistakesConfig::default();
    let mut rule = RuleDef {
        rule: "postgres-materialized-view-shape".into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("sqlInclude: [migrations/*.sql]").unwrap(),
        ..Default::default()
    };
    let requires = |rule: &RuleDef| {
        no_mistakes_core::codebase::rules::rule_selectors::catalog::application_requires_schema_catalog(
            Path::new("."),
            &config,
            rule,
            &[],
        )
    };
    assert!(!requires(&rule));
    rule.options["schemaCatalogPath"] = "schema.json".into();
    assert!(requires(&rule));
    rule.include = vec!["migrations/*.sql".into()];
    assert!(!requires(&rule));
}

#[cfg(feature = "test-instrumentation")]
fn case_root(rel: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(rel),
    )
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn ownerless_recovery_reuses_prepared_facts_without_second_parse() {
    let source = case_root("check-baseline/partial-coverage-preservation/legacy-ownerless-fixed");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    no_mistakes_core::ast::begin_parse_count(&root);
    let report = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_options(
            root.clone(),
            None,
            None,
            false,
            false,
            AnalysisOptions::default(),
        )
        .unwrap()
    };
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    let ratchet = report.baseline_ratchet.as_ref().expect("ratchet report");
    assert_eq!(ratchet.stale.len(), 1, "{ratchet:?}");
    for name in ["src/caller.ts", "lib/helper.ts"] {
        assert_eq!(counts.get(&root.join(name)), Some(&1), "{counts:?}");
    }
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files"),
        work.get("parse.files_after_extract"),
        "ownerless recovery must not parse files after extract: {work:?}"
    );
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn standalone_builder_preservation_reuses_prepared_facts_without_second_parse() {
    let source = case_root("check-baseline/partial-coverage-preservation/standalone-builder");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::check_runner::write_baseline(
        root.clone(),
        None,
        None,
        false,
        false,
        AnalysisOptions::default(),
    )
    .unwrap();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    no_mistakes_core::ast::begin_parse_count(&root);
    let report = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_options(
            root.clone(),
            Some(root.join("narrow.yml")),
            None,
            false,
            false,
            AnalysisOptions::default(),
        )
        .unwrap()
    };
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    let ratchet = report.baseline_ratchet.as_ref().expect("ratchet report");
    assert!(ratchet.stale.is_empty(), "{ratchet:?}");
    for name in ["builder/builder.ts", "src/clean.ts"] {
        assert_eq!(counts.get(&root.join(name)), Some(&1), "{counts:?}");
    }
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files"),
        work.get("parse.files_after_extract"),
        "standalone builder preservation must not parse files after extract: {work:?}"
    );
}
