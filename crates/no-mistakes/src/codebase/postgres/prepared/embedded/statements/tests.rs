use super::super::demand;
use super::{CheckFactPlan, EmbeddedSqlOptions, FileStatements, SqlLocationDemand};
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap,
};
use crate::codebase::postgres::check_analysis::file::embedded::prepared_embedded_sql;
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
use std::{path::PathBuf, sync::Arc};

fn fixture() -> (PathBuf, PathBuf) {
    let root = crate::codebase::ts_resolver::normalize_path(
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
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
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
            embedded_sql_rule_ids: [(profile.clone(), vec![scan])].into(),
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
    let root = crate::codebase::ts_resolver::normalize_path(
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
            (first, scan("postgres-required-predicates")),
            (second, scan("postgres-no-offset")),
        ]
        .into(),
        ..Default::default()
    };
    let run = |plan: &CheckFactPlan| prepared_embedded_sql(&root, &path, &source, &program, plan);
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let together = crate::diagnostics::with_observer(Some(observer.clone()), || run(&plan));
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
    let scan = |id| vec![EmbeddedSqlRuleScan::new(id, &[], &[]).unwrap()];
    let facts = collect(CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![plain.clone(), appends.clone(), other.clone()],
        embedded_sql_rule_ids: [
            (plain.clone(), scan("postgres-no-offset")),
            (appends.clone(), scan("postgres-sql-shape-policy")),
        ]
        .into(),
        ..Default::default()
    });
    let embedded = |options| facts.embedded_sql(&path, options).unwrap();
    assert_eq!(embedded(&plain).calls.len(), 1);
    assert!(embedded(&other).calls.is_empty());
    assert!(std::ptr::eq(embedded(&plain), embedded(&appends)));
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn exported_literal_retry_reuses_helper_summaries() {
    let root = crate::codebase::ts_resolver::normalize_path(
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
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let extracted = crate::diagnostics::with_observer(Some(observer.clone()), || {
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
