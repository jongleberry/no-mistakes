use super::package_roots::remember_package_root;
use super::project_relative_executor_scopes;
use super::setup::{or_empty_tsconfig, workspace_or_empty};
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::unproven_member_query_warning;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources,
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactMap,
    CheckFactPlan, CheckFileFacts,
};
use no_mistakes_core::codebase::package_analysis::load_indexed_from_source_store;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::{
    discover_visible_paths, FileIdMap, FileInventory, SourceStore,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
fn fixture_root() -> PathBuf {
    normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-lock-ordering/fixture/fail-scoped-relative-executors",
    ))
}

fn options() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@example/db", &[])
        .with_scoped_executors(&["openTransaction".into()], &["TxExecutor".into()])
}

fn sources_for(root: &Path) -> Arc<SourceStore> {
    Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &discover_visible_paths(root),
    ))))
}

fn plan() -> CheckFactPlan {
    CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![options()],
        ..CheckFactPlan::default()
    }
}

fn sql_of(map: &CheckFactMap, path: &Path) -> Vec<String> {
    map.embedded_sql(path, &options())
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .calls
        .iter()
        .filter_map(|call| call.sql_text.clone())
        .collect()
}

#[test]
fn unseeded_projection_keeps_only_the_configured_package() {
    let root = fixture_root();
    let inside = normalize_path(&root.join("packages/db/src/orders/lock.ts"));
    let outside = normalize_path(&root.join("packages/other/src/orders/lock.ts"));
    let transaction = normalize_path(&root.join("packages/db/src/transaction.ts"));
    let map = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![inside.clone(), outside.clone(), transaction.clone()],
        Vec::new(),
        plan(),
        None,
        sources_for(&root),
    );
    let inside_sql = sql_of(&map, &inside);
    assert!(
        inside_sql.iter().any(|sql| sql.contains("FROM orders")),
        "{inside_sql:?}"
    );
    assert!(
        inside_sql.iter().any(|sql| sql.contains("FROM accounts")),
        "{inside_sql:?}"
    );
    let inside_facts = map.embedded_sql(&inside, &options()).expect("inside");
    assert_eq!(inside_facts.matched_factory_names, ["openTransaction"]);
    assert_eq!(inside_facts.matched_type_names, ["TxExecutor"]);
    assert!(inside_facts.pending_relative.candidates.is_empty());
    let outside_facts = map.embedded_sql(&outside, &options()).expect("outside");
    assert!(outside_facts.calls.is_empty(), "{:?}", outside_facts.calls);
    assert!(outside_facts.matched_factory_names.is_empty());
    assert!(outside_facts.matched_type_names.is_empty());
    assert!(map
        .embedded_sql(&transaction, &options())
        .expect("transaction")
        .calls
        .is_empty());
}

#[test]
fn seeded_session_projection_uses_the_request_store() {
    let root = fixture_root();
    let session = AnalysisSession::disabled();
    let sources = session.visible_paths(&root).source_store_for(&root);
    let inside = normalize_path(&root.join("packages/db/src/orders/lock.ts"));
    let outside = normalize_path(&root.join("packages/other/src/orders/lock.ts"));
    let map = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        &root,
        (vec![inside.clone(), outside.clone()], Vec::new()),
        plan(),
        None,
        sources,
    );
    assert_eq!(sql_of(&map, &inside).len(), 2);
    assert!(sql_of(&map, &outside).is_empty());
}

#[test]
fn files_without_relative_candidates_are_left_untouched() {
    let path = PathBuf::from("/tmp/plain.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let mut files = FileIdMap::with_inventory(Arc::clone(&inventory));
    let call = EmbeddedSqlCall {
        sql_text: Some("SELECT 1".to_string()),
        ..EmbeddedSqlCall::default()
    };
    files.insert(path.clone(), {
        let mut __s = CheckFileFacts::default();
        __s.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
            embedded_sql: vec![(
                Arc::new(options()),
                Arc::new(EmbeddedSqlFileFacts {
                    forwarded_sql_slots: Default::default(),
                    sql_outputs: None,
                    lock_helper_summaries: Default::default(),
                    imported_lock_helpers: Default::default(),
                    inventory_helpers: Default::default(),
                    inventory_helper_invocations: Default::default(),
                    inventory_helper_calls: Default::default(),
                    transaction_callbacks: Default::default(),
                    path: path.clone(),
                    executor_bindings: Vec::new(),
                    calls: vec![call],
                    call_spans: vec![(0, 0)],
                    exported_helpers: Default::default(),
                    exported_programs: Default::default(),
                    silent_functions: Default::default(),
                    function_return_fragments: Default::default(),
                    exported_constants: Default::default(),
                    exported_const_records: Default::default(),
                    imported_record_escapes: Vec::new(),
                    static_fragments: Default::default(),
                    pending_imported: Vec::new(),
                    imported_call_lines: Default::default(),
                    source_comment_spans: Vec::new(),
                    rust: None,
                    rust_sql_executions: Vec::new(),
                    fragments: Vec::new(),
                    fragment_variants: Vec::new(),
                    fragment_sites: Vec::new(),
                    call_fragments: Default::default(),
                    runtime_loop_appends: Vec::new(),
                    param_append_fragments: Vec::new(),
                    matched_factory_names: Vec::new(),
                    matched_type_names: Vec::new(),
                    pending_relative: Default::default(),
                    undeclared_executor_types: Vec::new(),
                    unproven_member_queries: Vec::new(),
                    postgres_rule_ids: Vec::new(),
                    record_unproven_spans: true,
                    object_queries: Default::default(),
                    query_starts: Default::default(),
                    ratchet_unproven: None,
                    explain_write_rollback: Vec::new(),
                    composed_builders: Vec::new(),
                    unread_executor_lines: Vec::new(),
                }),
            )],
            ..Default::default()
        }
        .into_payload();
        __s
    });
    let sources = SourceStore::new(inventory);
    project_relative_executor_scopes(
        &AnalysisSession::disabled(),
        Path::new("/tmp"),
        &sources,
        None,
        &mut files,
        no_mistakes_core::codebase::postgres_analysis::LiteralSupport {
            facts: FileIdMap::default(),
            load: &|_| None,
        },
    );
    let stored = &files.get(&path).expect("file").postgres().embedded_sql[0].1;
    assert_eq!(stored.calls.len(), 1);
    assert!(stored.pending_relative.candidates.is_empty());
}

#[test]
fn unproven_member_queries_without_relative_candidates_use_the_warning_line() {
    let path = PathBuf::from("/tmp/unproven.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let mut files = FileIdMap::with_inventory(Arc::clone(&inventory));
    let other = EmbeddedSqlOptions::configured("@example/db", &["other".into()]);
    let spans = vec![(10, 20), (30, 40)];
    files.insert(path.clone(), {
        let mut __s = CheckFileFacts::default();
        __s.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
            embedded_sql: vec![
                (
                    Arc::new(options()),
                    embedded_facts(&path, spans.clone()).into(),
                ),
                (
                    Arc::new(other),
                    embedded_facts(&path, vec![(10, 20)]).into(),
                ),
            ],
            ..Default::default()
        }
        .into_payload();
        __s
    });
    let sources = SourceStore::new(inventory);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let count = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
        project_relative_executor_scopes(
            &AnalysisSession::disabled(),
            Path::new("/tmp"),
            &sources,
            None,
            &mut files,
            no_mistakes_core::codebase::postgres_analysis::LiteralSupport {
                facts: FileIdMap::default(),
                load: &|_| None,
            },
        )
    });
    assert_eq!(count, 2, "overlapping profiles count each span once");
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("postgres.unproven_member_query_sql")
            .copied(),
        Some(2)
    );
    assert_eq!(
        unproven_member_query_warning(count).as_deref(),
        Some("warning: 2 SQL-looking calls lack executor proof (use --format json to list sites)")
    );
    assert!(unproven_member_query_warning(0).is_none());
    let quiet = no_mistakes_core::diagnostics::InvocationObserver::new(false);
    let quiet_count = no_mistakes_core::diagnostics::with_observer(Some(quiet.clone()), || {
        project_relative_executor_scopes(
            &AnalysisSession::disabled(),
            Path::new("/tmp"),
            &sources,
            None,
            &mut files,
            no_mistakes_core::codebase::postgres_analysis::LiteralSupport {
                facts: FileIdMap::default(),
                load: &|_| None,
            },
        )
    });
    assert_eq!(quiet_count, 2);
    assert!(!quiet
        .snapshot()
        .work
        .contains_key("postgres.unproven_member_query_sql"));
}

#[test]
fn missing_source_keeps_an_unsuppressed_relative_member() {
    use crate::postgres::embedded::relative::{
        PendingRelativeCall, PendingRelativeScope, RelativeScopedCandidate,
    };
    let path = PathBuf::from("/tmp/missing-unproven.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let mut files = FileIdMap::with_inventory(Arc::clone(&inventory));
    let mut facts = embedded_facts(&path, Vec::new());
    facts.postgres_rule_ids = vec!["postgres-required-predicates".into()];
    facts.pending_relative = PendingRelativeScope {
        candidates: vec![RelativeScopedCandidate {
            specifier: "./missing".into(),
            imported_name: "openTransaction".into(),
            local_name: "openTransaction".into(),
            factory: true,
            type_import: false,
        }],
        calls: vec![PendingRelativeCall {
            seq: 0,
            owners: vec![0],
            call: EmbeddedSqlCall {
                callee: "query".into(),
                sql_text: Some("SELECT id FROM users".into()),
                ..EmbeddedSqlCall::default()
            },
        }],
        diagnostic_member_queries: std::collections::BTreeMap::from([(
            0,
            no_mistakes_postgres_engine::embedded::UnprovenMemberQuery {
                reason: None,
                span: (4, 12),
                line: 1,
                receiver: "db".into(),
                recovered_sql: Vec::new(),
                ratchet_only: false,
                suppressed: false,
            },
        )]),
        call_spans: std::collections::BTreeMap::from([(0, (4, 12))]),
        ..PendingRelativeScope::default()
    };
    files.insert(path.clone(), {
        let mut __s = CheckFileFacts::default();
        __s.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
            embedded_sql: vec![(Arc::new(options()), facts.into())],
            ..Default::default()
        }
        .into_payload();
        __s
    });
    let count = project_relative_executor_scopes(
        &AnalysisSession::disabled(),
        Path::new("/tmp"),
        &SourceStore::new(inventory),
        None,
        &mut files,
        no_mistakes_core::codebase::postgres_analysis::LiteralSupport {
            facts: FileIdMap::default(),
            load: &|_| None,
        },
    );
    assert_eq!(count, 1, "unreadable source must not suppress the span");
}

fn embedded_facts(path: &Path, spans: Vec<(u32, u32)>) -> EmbeddedSqlFileFacts {
    EmbeddedSqlFileFacts {
        forwarded_sql_slots: Default::default(),
        sql_outputs: None,
        lock_helper_summaries: Default::default(),
        imported_lock_helpers: Default::default(),
        inventory_helpers: Default::default(),
        inventory_helper_invocations: Default::default(),
        inventory_helper_calls: Default::default(),
        transaction_callbacks: Default::default(),
        path: path.to_path_buf(),
        executor_bindings: Vec::new(),
        calls: Vec::new(),
        call_spans: Vec::new(),
        exported_helpers: Default::default(),
        exported_programs: Default::default(),
        silent_functions: Default::default(),
        function_return_fragments: Default::default(),
        exported_constants: Default::default(),
        exported_const_records: Default::default(),
        imported_record_escapes: Vec::new(),
        static_fragments: Default::default(),
        pending_imported: Vec::new(),
        imported_call_lines: Default::default(),
        source_comment_spans: Vec::new(),
        rust: None,
        rust_sql_executions: Vec::new(),
        fragments: Vec::new(),
        fragment_variants: Vec::new(),
        fragment_sites: Vec::new(),
        call_fragments: Default::default(),
        runtime_loop_appends: Vec::new(),
        param_append_fragments: Vec::new(),
        matched_factory_names: Vec::new(),
        matched_type_names: Vec::new(),
        pending_relative: Default::default(),
        undeclared_executor_types: Vec::new(),
        unproven_member_queries: spans
            .into_iter()
            .map(
                |span| no_mistakes_postgres_engine::embedded::UnprovenMemberQuery {
                    reason: None,
                    span,
                    line: 1,
                    receiver: "db".into(),
                    recovered_sql: Vec::new(),
                    ratchet_only: false,
                    suppressed: false,
                },
            )
            .collect(),
        postgres_rule_ids: Vec::new(),
        record_unproven_spans: true,
        object_queries: Default::default(),
        query_starts: Default::default(),
        ratchet_unproven: None,
        explain_write_rollback: Vec::new(),
        composed_builders: Vec::new(),
        unread_executor_lines: Vec::new(),
    }
}

#[test]
fn missing_config_falls_back_without_inventing_a_package() {
    let root = PathBuf::from("/repo");
    let config = or_empty_tsconfig(&root, None);
    assert_eq!(config.dir, root);
    assert!(config.paths.is_empty());
    let present = Arc::new(TsConfig {
        dir: root.clone(),
        ..TsConfig::default()
    });
    assert!(Arc::ptr_eq(
        &or_empty_tsconfig(&root, Some(Arc::clone(&present))),
        &present
    ));
    let workspace = workspace_or_empty(Err(anyhow::anyhow!("missing manifest")));
    assert!(workspace.package_by_name("@example/db").is_none());
}

#[test]
fn package_roots_are_cached_only_for_named_workspace_packages() {
    let root = fixture_root();
    let sources = sources_for(&root);
    let workspace = Arc::new(load_indexed_from_source_store(&root, &sources).expect("workspace"));
    let mut cache = HashMap::new();
    let named = workspace
        .package_by_name("@example/db")
        .expect("db")
        .dir
        .clone();
    assert_eq!(
        remember_package_root(&mut cache, "@example/db", &workspace, Some(named.clone()))
            .as_deref(),
        Some(named.as_path())
    );
    assert_eq!(cache.get("@example/db"), Some(&named));
    assert!(
        remember_package_root(&mut cache, "@missing/pkg", &workspace, Some(named.clone()))
            .is_some()
    );
    assert!(!cache.contains_key("@missing/pkg"));
    assert!(remember_package_root(&mut cache, "../transaction", &workspace, Some(named)).is_some());
    assert!(!cache.contains_key("../transaction"));
    assert!(remember_package_root(&mut cache, "@example/db", &workspace, None).is_none());
}

fn shared_profiles() -> (PathBuf, FileIdMap<CheckFileFacts>) {
    use crate::postgres::extract_embedded_sql_from_source;
    let path = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/conditional-export-trust/kit/bun.mts"),
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let writer = EmbeddedSqlOptions::configured("@example/db", &["write".into()]);
    let reader = EmbeddedSqlOptions::configured("@example/db", &["read".into()])
        .with_scoped_executors(&[], &["Reader".into()]);
    let other = EmbeddedSqlOptions::configured("@example/db", &["other".into()])
        .with_scoped_executors(&[], &["Reader".into()]);
    let shared = Arc::new(extract_embedded_sql_from_source(&path, &source, &reader));
    let exporter = Arc::new(extract_embedded_sql_from_source(&path, &source, &writer));
    assert!(exporter.pending_relative.export_trust.is_some());
    assert!(shared.pending_relative.export_trust.is_none());
    let mut file = CheckFileFacts::default();
    file.postgres_mut().embedded_sql = vec![
        (Arc::new(reader), Arc::clone(&shared)),
        (Arc::new(writer), exporter),
        (Arc::new(other), shared),
    ];
    (path.clone(), FileIdMap::from_entries([(path, file)]))
}

#[test]
fn export_trust_preserves_unaffected_shared_profiles() {
    let (path, mut files) = shared_profiles();
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    super::export_trust::project(&mut files, &sources, &FileIdMap::default(), |_, _| None);
    let profiles = &files.get(&path).unwrap().postgres().embedded_sql;
    assert!(profiles[1].1.pending_relative.export_trust.is_none());
    assert!(Arc::ptr_eq(&profiles[0].1, &profiles[2].1));
}

#[test]
fn finishing_projection_releases_helper_inputs_without_copying_shared_calls() {
    let (path, mut files) = shared_profiles();
    let profiles = &files.get(&path).unwrap().postgres().embedded_sql;
    let shared = Arc::as_ptr(&profiles[0].1);
    let calls = profiles[1].1.calls.clone();
    assert!(
        !profiles[0].1.function_return_fragments.is_empty()
            || !profiles[0].1.exported_constants.is_empty()
            || !profiles[0].1.exported_programs.is_empty()
    );
    super::finish_projection(&mut files);
    let profiles = &files.get(&path).unwrap().postgres().embedded_sql;
    assert_eq!(shared, Arc::as_ptr(&profiles[0].1));
    assert!(Arc::ptr_eq(&profiles[0].1, &profiles[2].1));
    assert_eq!(calls, profiles[1].1.calls);
    for (_, record) in profiles {
        assert!(record.function_return_fragments.is_empty());
        assert!(record.exported_constants.is_empty());
        assert!(record.exported_programs.is_empty());
    }
}
