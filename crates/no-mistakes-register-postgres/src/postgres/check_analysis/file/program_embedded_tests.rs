use super::prepared_embedded_sql;
use crate::postgres::EmbeddedSqlOptions;
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/profile-walk-reuse"),
    )
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn base_profile() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@data-stores/psql", &[]).with_scoped_executors(
        &names(&[
            "beginTransaction",
            "beginBoundedTransaction",
            "checkoutPoolClient",
            "getTransactionClient",
        ]),
        &names(&[
            "TransactionQuery",
            "QueryExecutor",
            "PoolClient",
            "QueryOptions",
        ]),
    )
}

fn explain_profile(base: &EmbeddedSqlOptions) -> EmbeddedSqlOptions {
    let mut explain = base.clone();
    explain.track_explain_write_rollback = true;
    explain.track_explain_factory_handles = true;
    explain.track_explain_factory_disposal = true;
    explain
}

fn vouchington_profiles() -> Vec<EmbeddedSqlOptions> {
    let base = base_profile();
    let conflict = base.clone().with_exclude_executor_names(&names(&["read"]));
    let extra = base
        .clone()
        .with_extra_executor_names(Some(&names(&["readPool", "writePool"])));
    let explain = explain_profile(&extra);
    let mut inventory = extra.clone().with_exact_constant_origins();
    inventory.track_transaction_helpers = true;
    inventory.preserve_sql_receiver_identity = true;
    let mut written_rows = base.clone();
    written_rows.track_transaction_helpers = true;
    written_rows.follow_callable_transactions = true;
    written_rows.track_share_lock_writes = true;
    written_rows.track_redundant_prelocks = true;
    vec![base, conflict, extra, explain, inventory, written_rows]
}

fn run_and_verify(
    file: &str,
    profiles: Vec<EmbeddedSqlOptions>,
    postgres_grouping: bool,
    (walks, summaries): (u64, u64),
) -> Vec<(EmbeddedSqlOptions, crate::postgres::EmbeddedSqlFileFacts)> {
    let root = fixture_dir();
    let path = root.join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let program = oxc_parser::Parser::new(&allocator, &source, oxc_span::SourceType::ts())
        .parse()
        .program;
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: profiles,
        postgres_grouping,
        ..Default::default()
    };
    let run = |p: &CheckFactPlan| prepared_embedded_sql(&root, &path, &source, &program, p);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let together =
        no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || run(&plan));
    assert_eq!(together.len(), plan.embedded_sql_options.len());
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("postgres.embedded.collections").copied(),
            Some(walks),
            "{file}"
        );
        assert_eq!(
            work.get("postgres.embedded.function_summaries").copied(),
            Some(summaries),
            "{file}"
        );
    }
    for (options, facts) in &together {
        let single = CheckFactPlan {
            embedded_sql_options: vec![options.clone()],
            ..plan.clone()
        };
        assert!(facts == &run(&single)[0].1, "{file}: mismatch {options:?}");
    }
    together
}

#[test]
fn non_sql_file_collapses_all_vouchington_profiles_to_one_walk() {
    run_and_verify("non-sql.ts", vouchington_profiles(), true, (1, 1));
    run_and_verify("non-sql.ts", vouchington_profiles(), false, (2, 1));
}

#[test]
fn exact_read_token_and_backslash_escapes_preserve_distinct_walks() {
    let base = base_profile();
    let conflict = base.clone().with_exclude_executor_names(&names(&["read"]));
    let extra = base
        .clone()
        .with_extra_executor_names(Some(&names(&["readPool", "writePool"])));
    let set = vec![base, conflict, extra];
    run_and_verify("token-read.ts", set.clone(), false, (2, 1));
    run_and_verify("escaped.ts", set, false, (3, 1));
}

#[test]
fn explain_profile_reuses_base_walk_only_without_member_query_object() {
    let base = base_profile();
    let set = vec![base.clone(), explain_profile(&base)];
    let plain = run_and_verify("explain-plain.ts", set.clone(), false, (1, 1));
    assert!(!plain[1].1.explain_write_rollback.is_empty());
    let object = run_and_verify("explain-object.ts", set, false, (2, 1));
    assert!(!object[1].1.explain_write_rollback.is_empty());
}

#[test]
fn explain_profile_stays_separate_for_named_import_object_call() {
    let base = base_profile();
    let set = vec![base.clone(), explain_profile(&base)];
    run_and_verify("explain-named-object.ts", set, false, (2, 1));
}

#[test]
fn transaction_active_file_keeps_tx_profiles_separate_and_shares_summaries() {
    run_and_verify("tx-active.ts", vouchington_profiles(), false, (3, 1));
}

#[test]
fn deferred_names_share_one_walk_without_promoting_calls_or_leaking_lock_metadata() {
    let base = EmbeddedSqlOptions::configured("@sample/db", &["query".into()]);
    let mut locks = base.clone();
    locks.track_transaction_helpers = true;
    locks.follow_callable_transactions = true;
    locks.track_share_lock_writes = true;
    locks.track_redundant_prelocks = true;
    let profiles = vec![base.clone(), locks.clone()];
    run_and_verify("deferred-helper.ts", profiles.clone(), true, (2, 1));
    let results = run_and_verify("deferred-names.ts", profiles, true, (1, 1));
    for (options, facts) in results {
        assert!(facts.calls.is_empty());
        let calls = &facts.pending_relative.typed.named_calls;
        assert_eq!(calls.len(), 3);
        assert!(facts
            .pending_relative
            .typed
            .named_text
            .values()
            .any(|text| text.has_object()));
        for (_, call) in calls.values() {
            assert_eq!(call.lock_scope_analysis, options.track_transaction_helpers);
        }
    }
    let mut other_locks = locks.clone();
    other_locks.track_share_lock_writes = false;
    let mut routed = vec![base.clone(), locks.clone()];
    for options in &mut routed {
        options.executor_option_properties = names(&["client"]);
    }
    run_and_verify("deferred-names.ts", routed, true, (2, 1));
    run_and_verify(
        "deferred-names.ts",
        vec![base, locks, other_locks],
        true,
        (3, 1),
    );
}

#[test]
fn using_declaration_prevents_tx_inert_reuse() {
    let base = base_profile();
    let mut tx = base.clone();
    tx.track_transaction_helpers = true;
    run_and_verify("using-decl.ts", vec![tx, base], false, (2, 1));
}

#[test]
fn non_ascii_executor_and_factory_names_do_not_panic() {
    let base = base_profile();
    let with_exec = base
        .clone()
        .with_extra_executor_names(Some(&names(&["éexec"])));
    run_and_verify(
        "non-ascii-token.ts",
        vec![base.clone(), with_exec],
        false,
        (1, 1),
    );
    let mut with_factory = base.clone();
    with_factory.executor_factory_names.push("öfactory".into());
    with_factory.executor_factory_names.sort();
    with_factory.executor_factory_names.dedup();
    run_and_verify(
        "non-ascii-token.ts",
        vec![base, with_factory],
        false,
        (1, 1),
    );
}

#[test]
fn unrelated_escapes_share_walks_but_decoded_executor_names_split_them() {
    let base = EmbeddedSqlOptions::configured("@sample/db", &["run".into()]);
    let other = EmbeddedSqlOptions::configured("@sample/db", &["run".into(), "fetch".into()]);
    let profiles = vec![base, other];
    let shared = run_and_verify("unrelated-escape.ts", profiles.clone(), false, (1, 1));
    assert!(!shared[0].1.calls.is_empty());
    let split = run_and_verify("escaped-import.ts", profiles.clone(), false, (2, 1));
    assert_ne!(split[0].1.calls.len(), split[1].1.calls.len());
    run_and_verify("escaped-template.ts", profiles, false, (2, 1));
}
