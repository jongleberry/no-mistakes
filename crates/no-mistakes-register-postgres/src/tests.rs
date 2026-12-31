ctor::declarative::ctor! {
    // SAFETY: Test binary registers immutable static hook tables once at startup.
    #[ctor(unsafe)]
    fn register_postgres_for_unit_tests() {
        no_mistakes_core::codebase::postgres_analysis::register(&crate::ANALYSIS_HOOKS);
        no_mistakes_core::codebase::rules::rule_set::install_postgres_for_test(&crate::RULES);
    }
}

pub(crate) mod allocations {
    //! Count actual allocation requests only on the observing unit-test thread.
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    struct ObservedSystem;

    #[global_allocator]
    static ALLOCATOR: ObservedSystem = ObservedSystem;

    fn allocated(pointer: *mut u8) {
        if !pointer.is_null() {
            let _ = COUNT.try_with(|count| {
                if let Some(value) = count.get() {
                    count.set(Some(value + 1));
                }
            });
        }
    }

    // SAFETY: every operation forwards the original pointer/layout to System.
    unsafe impl GlobalAlloc for ObservedSystem {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
            let pointer = unsafe { System.alloc(layout) };
            allocated(pointer);
            pointer
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
            let pointer = unsafe { System.alloc_zeroed(layout) };
            allocated(pointer);
            pointer
        }

        unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            // SAFETY: the caller supplies a live System allocation, its layout, and a valid new size.
            let pointer = unsafe { System.realloc(pointer, layout, size) };
            allocated(pointer);
            pointer
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            // SAFETY: the caller supplies a live System allocation and the layout used to allocate it.
            unsafe { System.dealloc(pointer, layout) };
        }
    }

    pub(crate) fn observe<T>(run: impl FnOnce() -> T) -> (T, usize) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                COUNT.set(None);
            }
        }
        assert!(
            COUNT.replace(Some(0)).is_none(),
            "nested allocation observation"
        );
        let reset = Reset;
        let result = run();
        let count = COUNT.take().unwrap();
        drop(reset);
        (result, count)
    }
}

use super::{
    validate::SCHEMA_VALIDATORS, validate_embedded::EMBEDDED_VALIDATORS,
    validate_graph::GRAPH_VALIDATORS, RULES,
};
use crate::postgres::check_analysis::map::PostgresMapFacts;
use crate::postgres::prepared::{EmbeddedSqlParseFailure, PreparedPostgresFacts};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::rules::rule_set::{
    self, PostgresFilesystemRequest, PostgresGraphRequest,
};
use no_mistakes_core::codebase::rules::run::GraphRuleRequest;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig, TsConfigCatalog};
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::{
    load_v2_config,
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_rule_kernel::validate_options::ValidationContext;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) fn install_for_test() {
    rule_set::install_postgres_for_test(&RULES);
}

pub(crate) fn fixture_rule_options(
    yaml: &str,
) -> no_mistakes_rule_kernel::config::rules::RuleOptions {
    let mut options: no_mistakes_rule_kernel::config::rules::RuleOptions =
        serde_yaml::from_str(yaml).unwrap();
    if !options.contains_key("importSpecifier") {
        options.set("importSpecifier", "@example/db").unwrap();
    }
    options
}

#[test]
fn registered_postgres_rules_dispatch_with_and_without_prepared_facts() {
    let config = NoMistakesConfig::default();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let facts = CheckFactMap::default();
    let mut ids = BTreeSet::new();
    for rule_id in SCHEMA_VALIDATORS
        .iter()
        .chain(EMBEDDED_VALIDATORS.iter())
        .map(|(id, _)| *id)
        .chain([
            crate::postgres_explain_write_rollback::RULE_ID,
            crate::postgres_sql_statement_policy::RULE_ID,
        ])
    {
        assert!(ids.insert(rule_id), "duplicate dispatcher for {rule_id}");
        for facts in [None, Some(&facts)] {
            let result = (RULES.run_filesystem)(PostgresFilesystemRequest {
                rule_id,
                root: Path::new("."),
                config: &config,
                files: &[],
                sources: &sources,
                facts,
                import_scope: None,
                defer_suppression: false,
            });
            assert!(
                result.expect("registered rule handled").unwrap().is_empty(),
                "{rule_id}"
            );
        }
    }
    assert_eq!(ids.len(), 43);
    for rule_id in [
        crate::postgres_lock_reason::RULE_ID,
        crate::postgres_explain_write_rollback::RULE_ID,
    ] {
        let diagnostics = (RULES.run_diagnostics)(PostgresFilesystemRequest {
            rule_id,
            root: Path::new("."),
            config: &config,
            files: &[],
            sources: &sources,
            facts: Some(&facts),
            import_scope: None,
            defer_suppression: false,
        });
        assert!(diagnostics
            .expect("diagnostics rule handled")
            .unwrap()
            .findings
            .is_empty());
    }
    assert!((RULES.lock_inventory.require_standalone_application)(&config).is_err());
    assert!((RULES.held_client.checkout_methods)(&config).is_empty());
    assert!((RULES.held_client.factory_end_groups)(&config).is_empty());
}

#[test]
fn registered_validators_reject_invalid_options_for_all_48_rules() {
    let config = NoMistakesConfig::default();
    let context = ValidationContext {
        root: Path::new("."),
        config: &config,
    };
    let mut validated = BTreeSet::new();
    for rule_id in SCHEMA_VALIDATORS
        .iter()
        .chain(EMBEDDED_VALIDATORS.iter())
        .chain(GRAPH_VALIDATORS.iter())
        .map(|(id, _)| *id)
        .chain(std::iter::once(crate::postgres_lock_reason::RULE_ID))
    {
        assert!(validated.insert(rule_id), "duplicate validator {rule_id}");
        let rule = RuleDef {
            rule: rule_id.to_string(),
            options: no_mistakes_rule_kernel::config::rules::RuleOptions::new(false).unwrap(),
            ..Default::default()
        };
        let result = (RULES.validate)(&rule, &context).expect("registered rule validated");
        assert!(result.is_err(), "{rule_id} must reject boolean options");
    }
    assert_eq!(validated.len(), 48);
}

#[test]
fn every_registered_executor_rule_decodes_extensions_with_its_actual_option_type() {
    fn decode<T: for<'de> serde::Deserialize<'de> + Default>(rule: &RuleDef) {
        rule.try_rule_options::<T>().unwrap();
    }
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/extra.yml"
    )))
    .unwrap();
    let mut rule = config.rules[0].clone();
    macro_rules! check {
        ($module:ident) => {{
            rule.rule = stringify!($module).replace('_', "-");
            decode::<crate::$module::Options>(&rule);
        }};
    }
    check!(postgres_no_test_state_mutation);
    check!(postgres_bounded_statements);
    check!(postgres_explicit_columns);
    check!(postgres_generated_column_predicates);
    check!(postgres_no_generated_column_writes);
    check!(postgres_required_predicates);
    check!(postgres_sql_shape_policy);
    check!(postgres_no_offset);
    check!(postgres_no_duplicate_keyed_lookups);
    check!(postgres_indexed_predicates);
    check!(postgres_no_transformed_uuid_predicates);
    check!(postgres_conflict_ordering);
    check!(postgres_lock_ordering);
    check!(postgres_idempotent_insert);
    check!(postgres_require_query_annotation);
    check!(postgres_json_relation_ids);
    check!(postgres_grouping_not_aggregation);
}

#[test]
fn malformed_fragment_options_fail_check_with_graph() {
    install_for_test();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-fragment-escape/configs");
    let mut config = load_v2_config(&directory, Some(&directory.join("empty-tags.yml"))).unwrap();
    config.rules[0].options["trustedSqlTags"] = "invalid".into();
    config.rules[0].include.push("[".to_string());

    let error = crate::postgres_sql_fragment_escape::check_with_graph(
        &directory,
        &config,
        None,
        &CheckFactMap::default(),
        None,
        None,
    )
    .err()
    .expect("malformed fragment options must fail");
    assert!(
        error.to_string().contains("options.trustedSqlTags"),
        "{error:#}"
    );
}

#[test]
fn sqlx_input_failures_are_recorded_before_the_identifier_rule_runs() {
    let root = Path::new("/repo");
    let rule = RuleDef {
        rule: crate::postgres_no_unbounded_sql_identifier::RULE_ID.into(),
        scope: Some(RuleScope::Repository),
        include: vec!["src/**/*.rs".into()],
        options: serde_yaml::from_str(
            "importSpecifier: sqlx\nexecutorNames: [query]\ninclude: ['src/**/*.rs']",
        )
        .unwrap(),
        ..Default::default()
    };
    let application = Arc::new(rule.clone());
    let wrong_rule = Arc::new(RuleDef {
        rule: crate::postgres_no_mutable_sql_registry::RULE_ID.into(),
        ..rule.clone()
    });
    let failure = |application: &Arc<RuleDef>, path: &Path| EmbeddedSqlParseFailure {
        application: Arc::clone(application),
        path: path.to_path_buf(),
        message: "cannot parse string into token stream".into(),
    };
    let mut config = NoMistakesConfig::default();
    config.rules.push(rule);
    let prepared = PreparedPostgresFacts {
        embedded_parse_failures: vec![
            failure(&application, &root.join("src/broken.rs")),
            failure(&application, &root.join("src/broken.ts")),
            failure(&application, &root.join("tests/broken.rs")),
            failure(&wrong_rule, &root.join("src/other.rs")),
        ],
        ..Default::default()
    };
    let map_facts = PostgresMapFacts {
        prepared,
        ..Default::default()
    };
    let mut shared = CheckFactMap::default();
    shared.postgres_payload = map_facts.into_payload();
    let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
    let session = AnalysisSession::disabled();
    let mut request = GraphRuleRequest::for_test(root, &config, &shared, None);
    request.dependency_graph = Some(&graph);
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    (RULES.run_graph)(
        PostgresGraphRequest {
            request: &request,
            prepared_graph: None,
            session: Some(&session),
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(findings.is_empty());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].consumer,
        crate::postgres_no_unbounded_sql_identifier::RULE_ID
    );
    assert_eq!(
        failures[0].file.as_deref(),
        Some(root.join("src/broken.rs").as_path())
    );
    assert_eq!(failures[0].message, "cannot parse string into token stream");
}

#[test]
fn fragment_escape_without_session_propagates_recorded_gaps() {
    install_for_test();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases");
    let root =
        normalize_path(&fixtures.join("rules/postgres-sql-fragment-escape/fixtures/missing-load"));
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let shared = collect_check_facts(
        &root,
        vec![root.join("columns.ts"), root.join("relevant.ts")],
        CheckFactPlan {
            graph: TsFactPlan {
                imports: true,
                value_flow: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let mut request = GraphRuleRequest::for_test(&root, &config, &shared, None);
    request.tsconfig_catalog = Some(&catalog);
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    let err = (RULES.run_graph)(
        PostgresGraphRequest {
            request: &request,
            prepared_graph: None,
            session: None,
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )
    .expect_err("none session must propagate gaps rather than dropping them");
    assert!(err.to_string().contains("no recorded specifier"), "{err:#}");
}

#[test]
fn standalone_dispatch_prepares_the_same_shape_findings() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-shape-policy/fixture/prepared"),
    );
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = [root.join("src/builders.ts")];
    let sources = crate::source_store_for_files(&files);
    let result = (RULES.run_filesystem)(PostgresFilesystemRequest {
        rule_id: crate::postgres_sql_shape_policy::RULE_ID,
        root: &root,
        config: &config,
        files: &files,
        sources: &sources,
        facts: None,
        import_scope: None,
        defer_suppression: false,
    })
    .expect("sql-shape-policy registered")
    .unwrap();
    assert_eq!(result.len(), 2);
}

#[test]
fn every_executor_rule_decodes_extensions_with_its_actual_option_type() {
    fn decode<T: for<'de> serde::Deserialize<'de> + Default>(
        rule: &no_mistakes_core::config::v2::schema::RuleDef,
    ) {
        rule.try_rule_options::<T>().unwrap();
    }

    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/extra.yml"
    )))
    .unwrap();
    let mut rule = config.rules[0].clone();
    rule.rule = "postgres-sql-statement-policy".into();
    decode::<crate::postgres_sql_statement_policy::Options>(&rule);
    rule.rule = "postgres-require-query-annotation".into();
    decode::<crate::postgres_unmatched_executors::Options>(&rule);
    decode::<crate::postgres_undeclared_executors::Options>(&rule);
    for id in [
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
    ] {
        rule.rule = id.into();
        decode::<crate::postgres_sql_cross_file::Options>(&rule);
    }
}

#[test]
fn materialized_postgres_project_scope_decodes_real_schema_rule_options() {
    let parse = |yaml: &str| {
        no_mistakes_core::config::v2::discover::parse_v2_config_quiet(
            Path::new("."),
            yaml,
            Path::new(".no-mistakes.yml"),
        )
        .unwrap()
    };
    let locked = parse(
        r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-identifier-length
    projects: [db]
"#,
    );
    let id_len: no_mistakes_postgres_rules::identifier_length::Options =
        locked.rules[0].try_rule_options().unwrap();
    assert!(id_len.sql_include.is_empty());
    assert!(id_len.sql_include_locked);

    let naming = parse(
        r#"
projects:
  db:
    root: backend
    postgres:
      schemaCatalogPath: catalog.json
      executors:
        importSpecifier: "@example/db"
        factoryNames: [beginTransaction]
        typeNames: [TransactionQuery]
        trustedSqlTags: [{ module: "@example/db", name: sql }]
rules:
  - rule: postgres-column-naming
    projects: [db]
  - rule: postgres-key-column-types
    projects: [db]
    options:
      allowedTypes: [uuid]
  - rule: postgres-relational-storage
    projects: [db]
"#,
    );
    let column: no_mistakes_postgres_rules::column_naming::Options =
        naming.rules[0].try_rule_options().unwrap();
    assert_eq!(column.schema_catalog_path, "backend/catalog.json");
    let keys: no_mistakes_postgres_rules::key_column_types::Options =
        naming.rules[1].try_rule_options().unwrap();
    assert_eq!(keys.schema_catalog_path, "backend/catalog.json");
    assert_eq!(keys.allowed_types, ["uuid"]);
    let storage: no_mistakes_postgres_rules::relational_storage::Options =
        naming.rules[2].try_rule_options().unwrap();
    assert_eq!(storage.schema_catalog_path, "backend/catalog.json");
}
