use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn relative_projection_clears_unproven_transactions_from_imported_templates() {
    let path = crate::test_support::rule_fixture_root("postgres-lock-reason")
        .join("option-routing/src/relative-options.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_executor_option_properties(&["executor".into()]);
    options.track_transaction_helpers = true;
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(facts.pending_imported.len(), 2);
    assert!(facts.pending_imported.iter().all(|pending| {
        pending.template.transaction_id.is_some() && pending.template.executor_transaction_known
    }));

    super::project_relative_scoped_facts(&mut facts, None, |_| None);

    assert!(facts.pending_imported.iter().all(|pending| {
        pending.template.transaction_id.is_none() && !pending.template.executor_transaction_known
    }));
}

#[test]
fn imported_lock_helpers_keep_only_proven_transaction_isolation() {
    use no_mistakes_postgres_sql::statement_facts::SqlIsolation;

    let path = crate::test_support::rule_fixture_root("postgres-lock-reason")
        .join("review-imported-effects/src/imported-lock-helper.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &["TransactionQuery".into()]);
    options.track_transaction_helpers = true;
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);

    super::project_relative_scoped_facts(&mut facts, None, |_| None);

    let mut proven = Vec::new();
    for invocation in &facts.imported_lock_helpers {
        let call = &invocation.call;
        if call.executor_transaction_known {
            proven.push(call.transaction_isolation);
        } else {
            assert_eq!(call.transaction_isolation, SqlIsolation::Unknown);
            assert!(call.transaction_id.is_none());
        }
    }
    assert_eq!(proven, [SqlIsolation::Serializable, SqlIsolation::Other]);
}

#[test]
fn relative_projection_rechecks_pending_factories_used_by_imported_lock_helpers() {
    use no_mistakes_postgres_sql::statement_facts::SqlIsolation;

    let path = crate::test_support::rule_fixture_root("postgres-lock-reason")
        .join("review-imported-effects/src/pending-lock-helper.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &["TransactionQuery".into()]);
    options.track_transaction_helpers = true;
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(facts.imported_lock_helpers.len(), 2);
    assert!(facts.imported_lock_helpers.iter().all(|invocation| {
        invocation.call.executor_transaction_known && invocation.call.transaction_id.is_some()
    }));

    super::project_relative_scoped_facts(&mut facts, None, |_| None);

    assert!(facts.imported_lock_helpers.iter().all(|invocation| {
        let call = &invocation.call;
        !call.executor_transaction_known
            && call.transaction_id.is_none()
            && call.transaction_isolation == SqlIsolation::Unknown
    }));
}

#[test]
fn imported_helper_shares_the_callers_execution_order() {
    let path = crate::test_support::rule_fixture_root("postgres-lock-reason")
        .join("review-imported-effects/src/imported-helper-after-set.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &["TransactionQuery".into()]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&path, &source, &options);

    let setting = facts
        .calls
        .iter()
        .find(|call| {
            call.sql_text.as_deref() == Some("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        })
        .expect("transaction setting call");
    let [invocation] = facts.imported_lock_helpers.as_slice() else {
        panic!("expected one imported lock helper");
    };
    assert!(invocation.resolve_helper);
    assert_ne!(setting.execution_scope, 0);
    assert_eq!(invocation.call.execution_scope, setting.execution_scope);
    assert!(invocation.call.execution_range.0 > setting.execution_range.1);
}

#[test]
fn imported_helper_receiver_uses_identity_at_argument_evaluation() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-receiver-reassignment.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_transaction_executor_types(&["TransactionQuery".into()]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let invocation = facts
        .imported_lock_helpers
        .iter()
        .find(|invocation| invocation.name == "importedLock")
        .expect("imported helper invocation");
    assert!(
        !invocation.call.executor_transaction_known,
        "{:?}",
        invocation.call
    );
    assert!(
        invocation.call.transaction_id.is_none(),
        "{:?}",
        invocation.call
    );

    let preserved = facts
        .imported_lock_helpers
        .iter()
        .filter(|invocation| invocation.name == "importedLock")
        .nth(1)
        .expect("receiver-first imported helper invocation");
    assert!(
        preserved.call.executor_transaction_known,
        "{:?}",
        preserved.call
    );
    assert!(
        preserved.call.transaction_id.is_some(),
        "{:?}",
        preserved.call
    );
}

#[test]
fn fixed_loop_marks_only_repeated_transaction_helpers() {
    let name = "transaction-fixed-loop.ts";
    let source = super::tests::read_fixture(name);
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&super::tests::fixture(name), &source, &options);
    let [inside, after, conditional, optional, shadowed] = facts.imported_lock_helpers.as_slice()
    else {
        panic!(
            "unexpected helper lines: {:?}",
            facts
                .imported_lock_helpers
                .iter()
                .map(|h| h.call.line)
                .collect::<Vec<_>>()
        );
    };
    for helper in [conditional, optional, shadowed] {
        assert!(helper.call.execution_loop.is_some());
        assert!(!helper.resolve_helper);
    }
    assert!(!inside.resolve_helper);
    assert!(inside.call.executor_transaction_known);
    assert!(!inside.call.execution_awaited);
    assert_eq!(after.call.execution_loop, None);
    assert_eq!(
        inside.call.execution_loop,
        Some(u32::try_from(source.find("for (").unwrap()).unwrap())
    );
}
