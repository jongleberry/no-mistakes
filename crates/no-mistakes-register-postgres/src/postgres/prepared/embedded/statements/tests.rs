use super::super::demand;
use super::{CheckFactPlan, EmbeddedSqlOptions, FileStatements, SqlLocationDemand};
use crate::postgres::check_analysis::file::embedded::prepared_embedded_sql;
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap,
};
use no_mistakes_core::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
use std::{path::PathBuf, sync::Arc};

fn fixture() -> (PathBuf, PathBuf) {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/prepared-profile-sharing"),
    );
    let path = root.join("src/report.ts");
    (root, path)
}

fn profile(specifier: &str) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured(specifier, &["query".into()])
        .with_scoped_executors(&[], &["Reader".into()])
}

/// Another rule's profile for the same executors: it recovers the same calls.
fn appends_profile() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions {
        track_runtime_loop_appends: true,
        ..profile("@db/a")
    }
}

fn collect(plan: CheckFactPlan) -> CheckFactMap {
    let (root, path) = fixture();
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![path],
        vec![],
        plan,
        None,
        sources,
    )
}

#[test]
fn profiles_share_statements_only_for_equal_calls_and_equal_demand() {
    let (_, path) = fixture();
    let plain = profile("@db/a");
    let appends = appends_profile();
    // This flag is part of each recovered call, so the calls differ.
    let share_locks = EmbeddedSqlOptions {
        track_share_lock_writes: true,
        ..profile("@db/a")
    };
    let lookups = EmbeddedSqlOptions {
        track_lookup_key_bindings: true,
        ..profile("@db/a")
    };
    let other = profile("@db/b");
    let facts = collect(CheckFactPlan {
        postgres_dml: true,
        embedded_sql: true,
        embedded_sql_options: vec![
            plain.clone(),
            appends.clone(),
            share_locks.clone(),
            lookups.clone(),
            other.clone(),
        ],
        ..Default::default()
    });
    let statements = |profile| facts.postgres_statements(&path, Some(profile)).unwrap();
    assert_eq!(statements(&plain).len(), 1);
    assert!(std::ptr::eq(statements(&plain), statements(&appends)));
    for separate in [&share_locks, &lookups] {
        assert_eq!(statements(separate).len(), 1);
        assert!(!std::ptr::eq(statements(&plain), statements(separate)));
    }
    assert!(statements(&other).is_empty());
}

#[test]
fn only_files_the_shared_facts_own_are_reused() {
    let (_, path) = fixture();
    let profile = profile("@db/a");
    let plan = CheckFactPlan {
        postgres_dml: true,
        embedded_sql: true,
        embedded_sql_options: vec![profile.clone()],
        ..Default::default()
    };
    let facts = collect(plan.clone());
    let file = facts.embedded_sql(&path, &profile).unwrap();
    let demand = demand::for_profile(&plan, &[]);
    let mut statements = FileStatements::default();
    let mut project = |retained| {
        let full = SqlLocationDemand::Full;
        statements.project(file, retained, &plan, &profile, &demand, full)
    };
    let transient = project(None);
    let owned = project(Some(file));
    assert!(!Arc::ptr_eq(&transient, &owned));
    assert!(Arc::ptr_eq(&owned, &project(None)));
}

#[test]
fn a_profile_keeps_only_the_facts_its_rules_read() {
    let (_, path) = fixture();
    let rules = [
        ("postgres-bounded-statements", (1, 0, None)),
        ("postgres-grouping-not-aggregation", (0, 1, None)),
        ("postgres-sql-shape-policy", (0, 0, Some(1))),
        ("postgres-no-offset", (0, 0, Some(1))),
        ("postgres-required-predicates", (0, 0, None)),
    ];
    for (rule, expected) in rules {
        let profile = profile("@db/a");
        let scan = EmbeddedSqlRuleScan::new(rule, &[], &[]).unwrap();
        let facts = collect(CheckFactPlan {
            postgres_dml: true,
            postgres_bounds: true,
            postgres_grouping: true,
            postgres_fragments: true,
            embedded_sql: true,
            embedded_sql_options: vec![profile.clone()],
            embedded_sql_rule_ids: [(profile.clone().into(), vec![scan])].into(),
            ..Default::default()
        });
        let statement = &facts.postgres_statements(&path, Some(&profile)).unwrap()[0];
        let fragments = facts.postgres_fragments(&path, &profile);
        assert_eq!(
            (
                statement.bounds.len(),
                statement.grouping_queries.len(),
                fragments.ok().map(|fragments| fragments.len()),
            ),
            expected,
            "{rule}"
        );
    }
}

#[test]
fn only_locally_indistinguishable_executor_types_share_a_walk() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/executor-type-walks"),
    );
    let path = root.join("src/consumers.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let program = oxc_parser::Parser::new(&allocator, &source, oxc_span::SourceType::ts())
        .parse()
        .program;
    let typed = |name: &str| profile("./report").with_scoped_executors(&[], &[name.into()]);
    let first = typed("First");
    let second = typed("Second");
    let head = typed("Head");
    let scan = |rule| vec![EmbeddedSqlRuleScan::new(rule, &[], &[]).unwrap()];
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![
            first.clone(),
            second.clone(),
            head.clone(),
            profile("./report").with_scoped_executors(&[], &[]),
            typed("Reader"),
            typed("accounts"),
        ],
        embedded_sql_head_calls_only: vec![head],
        embedded_sql_rule_ids: [
            (first.into(), scan("postgres-required-predicates")),
            (second.into(), scan("postgres-no-offset")),
        ]
        .into(),
        ..Default::default()
    };
    let run = |plan: &CheckFactPlan| prepared_embedded_sql(&root, &path, &source, &program, plan);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let together =
        no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || run(&plan));
    assert_eq!(together.len(), 6);
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        assert_eq!(
            observer
                .snapshot()
                .work
                .get("postgres.embedded.collections"),
            Some(&5)
        );
        assert_eq!(
            observer
                .snapshot()
                .work
                .get("postgres.embedded.function_summaries"),
            Some(&5)
        );
    }
    for (options, facts) in together {
        let mut single = plan.clone();
        single.embedded_sql_options = vec![options.clone()];
        assert!(facts == run(&single)[0].1, "profile {options:?}");
    }
}

#[test]
fn declared_types_are_kept_once_per_file_and_released_after_projection() {
    let (root, path) = fixture();
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![profile("@db/a"), appends_profile()],
        ..Default::default()
    };
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(&path).unwrap();
    let program = oxc_parser::Parser::new(&allocator, &source, source_type)
        .parse()
        .program;
    let extracted = prepared_embedded_sql(&root, &path, &source, &program, &plan);
    let module = |index: usize| &extracted[index].1.pending_relative.typed.module;
    assert_ne!(**module(0), Default::default());
    assert!(Arc::ptr_eq(module(0), module(1)));

    let facts = collect(plan);
    for profile in [profile("@db/a"), appends_profile()] {
        let embedded = facts.embedded_sql(&path, &profile).unwrap();
        assert_eq!(embedded.calls.len(), 1);
        assert_eq!(*embedded.pending_relative.typed.module, Default::default());
    }
}

#[test]
fn equal_embedded_facts_share_storage_across_rule_profiles() {
    let (_, path) = fixture();
    let plain = profile("@db/a");
    let appends = appends_profile();
    let other = profile("@db/b");
    let plain_key = Arc::new(plain.clone());
    let appends_key = Arc::new(appends.clone());
    let scan = |id| vec![EmbeddedSqlRuleScan::new(id, &[], &[]).unwrap()];
    let facts = collect(CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![plain.clone(), appends.clone(), other.clone()],
        embedded_sql_rule_ids: [
            (Arc::clone(&plain_key), scan("postgres-no-offset")),
            (Arc::clone(&appends_key), scan("postgres-sql-shape-policy")),
        ]
        .into(),
        ..Default::default()
    });
    let shared = &facts.ts.get(&path).unwrap().postgres().embedded_sql;
    for key in [&plain_key, &appends_key] {
        assert!(shared
            .iter()
            .any(|(candidate, _)| Arc::ptr_eq(candidate, key)));
    }
    let embedded = |options| facts.embedded_sql(&path, options).unwrap();
    assert_eq!(embedded(&plain).calls.len(), 1);
    assert!(embedded(&other).calls.is_empty());
    assert!(std::ptr::eq(embedded(&plain), embedded(&appends)));
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn exported_literal_retry_reuses_helper_summaries() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/exported-paired-find-demo"),
    );
    let path = root.join("pairs.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(&path).unwrap();
    let program = oxc_parser::Parser::new(&allocator, &source, source_type)
        .parse()
        .program;
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![profile("@example/db")],
        ..Default::default()
    };
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let extracted = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
        prepared_embedded_sql(&root, &path, &source, &program, &plan)
    });
    assert!(extracted[0].1.pending_relative.export_trust.is_some());
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("postgres.embedded.function_summaries"),
        Some(&1)
    );
}

#[test]
fn walk_only_inventory_scratch_is_empty_and_projection_fields_release() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-lock-written-rows-only/fixture/helper-imported-written"),
    );
    let helper_path = root.join("src/helper.ts");
    let query_path = root.join("src/query.ts");
    let mut tracked = EmbeddedSqlOptions::configured("@example/db", &[])
        .with_scoped_executors(&["beginTransaction".into()], &["TransactionQuery".into()]);
    tracked.track_transaction_helpers = true;
    let source = std::fs::read_to_string(&helper_path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(&helper_path).unwrap();
    let program = oxc_parser::Parser::new(&allocator, &source, source_type)
        .parse()
        .program;
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![tracked.clone()],
        ..Default::default()
    };
    let extracted = prepared_embedded_sql(&root, &helper_path, &source, &program, &plan);
    let before = &extracted[0].1;
    let inv = &before.inventory_helpers;
    assert!(inv.imports.is_empty());
    assert!(inv.library_statements.is_empty());
    assert!(inv.module_objects.is_empty());
    assert_eq!(inv.object_changes, Default::default());
    assert!(inv.value_uses.is_empty());
    assert!(inv.identity_stores.is_empty());
    assert!(inv.left_slots.is_empty());
    assert!(inv.opened_sql.is_empty());
    assert!(!inv.top_level.is_empty());
    assert!(!inv.sql_names.summaries.is_empty() || !inv.sql_names.imports.is_empty());
    assert!(!before.lock_helper_summaries.is_empty());

    let files = vec![helper_path.clone(), query_path];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files,
        vec![],
        plan,
        None,
        sources,
    );
    let after = facts.embedded_sql(&helper_path, &tracked).unwrap();
    assert!(after.inventory_helpers.top_level.is_empty());
    assert!(after.inventory_helpers.scoped.is_empty());
    assert!(after.inventory_helpers.library.is_empty());
    assert!(after.inventory_helpers.sql_names.summaries.is_empty());
    assert!(after.inventory_helpers.sql_names.imports.is_empty());
    assert!(after.inventory_helpers.collections.is_empty());
    assert!(after.inventory_helpers.repeated.is_empty());
    assert!(after.inventory_helpers.deferred_member_calls.is_empty());
    assert!(after.inventory_helpers.queries.is_empty());
    assert!(after.lock_helper_summaries.is_empty());
    assert!(after.imported_lock_helpers.is_empty());
    assert!(after.inventory_helper_invocations.is_empty());
    assert!(after.exported_helpers.is_empty());
    assert!(after.exported_programs.is_empty());
    assert!(after.silent_functions.is_empty());
    assert!(after.function_return_fragments.is_empty());
    assert!(after.exported_constants.is_empty());
    assert!(after.exported_const_records.is_empty());
    assert!(after.imported_record_escapes.is_empty());
    assert!(after.pending_imported.is_empty());
    assert!(after.forwarded_sql_slots.is_empty());
    assert!(!after.record_unproven_spans);
    assert_eq!(after.pending_relative, Default::default());
}

#[test]
fn profiles_differing_only_in_released_fields_reshare_storage() {
    let (_, path) = fixture();
    let included = profile("@db/a");
    let excluded = appends_profile();
    let scan_included = EmbeddedSqlRuleScan::new("postgres-no-offset", &[], &[]).unwrap();
    let scan_excluded =
        EmbeddedSqlRuleScan::new("postgres-no-offset", &["other/**".into()], &[]).unwrap();
    let facts = collect(CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![included.clone(), excluded.clone()],
        embedded_sql_rule_ids: [
            (included.clone().into(), vec![scan_included]),
            (excluded.clone().into(), vec![scan_excluded]),
        ]
        .into(),
        ..Default::default()
    });
    let first = facts.embedded_sql(&path, &included).unwrap();
    let second = facts.embedded_sql(&path, &excluded).unwrap();
    assert!(!first.record_unproven_spans);
    assert!(!second.record_unproven_spans);
    assert!(std::ptr::eq(first, second));
}

#[test]
fn release_projection_state_retains_inventory_queries_only_when_requested() {
    let mut facts = crate::postgres::EmbeddedSqlFileFacts::default();
    facts
        .inventory_helpers
        .queries
        .insert((1, 2), Default::default());
    let vacant_module = Arc::default();
    assert!(facts.has_projection_state(false));
    assert!(!facts.has_projection_state(true));

    let mut kept = facts.clone();
    kept.release_projection_state(true, &vacant_module);
    assert_eq!(kept.inventory_helpers.queries.len(), 1);

    let mut dropped = facts;
    dropped.release_projection_state(false, &vacant_module);
    assert!(dropped.inventory_helpers.queries.is_empty());
}

#[test]
fn embedded_sql_profile_options_share_arc_across_files_after_projection() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-lock-written-rows-only/fixture/helper-imported-written"),
    );
    let helper_path = root.join("src/helper.ts");
    let query_path = root.join("src/query.ts");
    let mut tracked = EmbeddedSqlOptions::configured("@example/db", &[])
        .with_scoped_executors(&["beginTransaction".into()], &["TransactionQuery".into()]);
    tracked.track_transaction_helpers = true;
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![tracked],
        ..Default::default()
    };
    let files = vec![helper_path.clone(), query_path.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files,
        vec![],
        plan,
        None,
        sources,
    );
    let helper_opts = &facts.ts.get(&helper_path).unwrap().postgres().embedded_sql[0].0;
    let query_opts = &facts.ts.get(&query_path).unwrap().postgres().embedded_sql[0].0;
    assert!(Arc::ptr_eq(helper_opts, query_opts));
}
