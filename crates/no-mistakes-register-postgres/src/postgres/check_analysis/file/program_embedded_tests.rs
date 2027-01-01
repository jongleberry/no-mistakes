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

fn base_profile() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@data-stores/psql", &[]).with_scoped_executors(
        &[
            "beginTransaction".into(),
            "beginBoundedTransaction".into(),
            "checkoutPoolClient".into(),
            "getTransactionClient".into(),
        ],
        &[
            "TransactionQuery".into(),
            "QueryExecutor".into(),
            "PoolClient".into(),
            "QueryOptions".into(),
        ],
    )
}

fn vouchington_profiles() -> Vec<EmbeddedSqlOptions> {
    let base = base_profile();
    let conflict = base.clone().with_exclude_executor_names(&["read".into()]);
    let extra = base
        .clone()
        .with_extra_executor_names(Some(&["readPool".into(), "writePool".into()]));
    let mut explain = extra.clone();
    explain.track_explain_write_rollback = true;
    explain.track_explain_factory_handles = true;
    explain.track_explain_factory_disposal = true;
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
    expected_walks: Option<u64>,
    expected_summaries: Option<u64>,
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
    let run = |plan: &CheckFactPlan| prepared_embedded_sql(&root, &path, &source, &program, plan);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let together =
        no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || run(&plan));
    assert_eq!(together.len(), plan.embedded_sql_options.len());
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        let snapshot = observer.snapshot();
        if let Some(expected) = expected_walks {
            assert_eq!(
                snapshot.work.get("postgres.embedded.collections").copied(),
                Some(expected),
                "{file}: unexpected walk count"
            );
        }
        if let Some(expected) = expected_summaries {
            assert_eq!(
                snapshot
                    .work
                    .get("postgres.embedded.function_summaries")
                    .copied(),
                Some(expected),
                "{file}: unexpected function_summaries count"
            );
        }
    }
    for (options, facts) in &together {
        let mut single = plan.clone();
        single.embedded_sql_options = vec![options.clone()];
        let alone = &run(&single)[0].1;
        assert!(facts == alone, "{file}: mismatch for profile {options:?}");
    }
    together
}

#[test]
fn non_sql_file_collapses_all_vouchington_profiles_to_one_walk() {
    run_and_verify("non-sql.ts", vouchington_profiles(), true, Some(1), Some(1));
    run_and_verify(
        "non-sql.ts",
        vouchington_profiles(),
        false,
        Some(2),
        Some(1),
    );
}

#[test]
fn exact_read_token_and_backslash_escapes_preserve_distinct_walks() {
    let base = base_profile();
    let conflict = base.clone().with_exclude_executor_names(&["read".into()]);
    let extra = base
        .clone()
        .with_extra_executor_names(Some(&["readPool".into(), "writePool".into()]));
    run_and_verify(
        "token-read.ts",
        vec![base.clone(), conflict.clone(), extra.clone()],
        false,
        Some(2),
        Some(1),
    );
    run_and_verify(
        "escaped.ts",
        vec![base, conflict, extra],
        false,
        Some(3),
        Some(1),
    );
}

#[test]
fn explain_profile_reuses_base_walk_only_without_member_query_object() {
    let base = base_profile();
    let mut explain = base.clone();
    explain.track_explain_write_rollback = true;
    explain.track_explain_factory_handles = true;
    explain.track_explain_factory_disposal = true;
    let plain = run_and_verify(
        "explain-plain.ts",
        vec![base.clone(), explain.clone()],
        false,
        Some(1),
        Some(1),
    );
    assert!(!plain[1].1.explain_write_rollback.is_empty());
    let object = run_and_verify(
        "explain-object.ts",
        vec![base, explain],
        false,
        Some(2),
        Some(1),
    );
    assert!(!object[1].1.explain_write_rollback.is_empty());
}

#[test]
fn explain_profile_stays_separate_for_named_import_object_call() {
    let base = base_profile();
    let mut explain = base.clone();
    explain.track_explain_write_rollback = true;
    explain.track_explain_factory_handles = true;
    explain.track_explain_factory_disposal = true;
    run_and_verify(
        "explain-named-object.ts",
        vec![base, explain],
        false,
        Some(2),
        Some(1),
    );
}

#[test]
fn transaction_active_file_keeps_tx_profiles_separate_and_shares_summaries() {
    run_and_verify(
        "tx-active.ts",
        vouchington_profiles(),
        false,
        Some(3),
        Some(1),
    );
}

#[test]
fn using_declaration_prevents_tx_inert_reuse() {
    let base = base_profile();
    let mut tx = base.clone();
    tx.track_transaction_helpers = true;
    run_and_verify("using-decl.ts", vec![tx, base], false, Some(2), Some(1));
}

#[test]
fn non_ascii_executor_and_factory_names_do_not_panic() {
    let base = base_profile();
    let with_exec = base
        .clone()
        .with_extra_executor_names(Some(&["éexec".into()]));
    run_and_verify(
        "non-ascii-token.ts",
        vec![base.clone(), with_exec],
        false,
        Some(1),
        Some(1),
    );
    let mut with_factory = base.clone();
    with_factory.executor_factory_names.push("öfactory".into());
    with_factory.executor_factory_names.sort();
    with_factory.executor_factory_names.dedup();
    run_and_verify(
        "non-ascii-token.ts",
        vec![base, with_factory],
        false,
        Some(1),
        Some(1),
    );
}
