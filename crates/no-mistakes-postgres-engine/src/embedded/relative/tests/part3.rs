use super::*;

#[test]
fn relative_imports_stay_unresolved_until_projection() {
    let pending = extract("scoped-relative-pending.ts", &scoped("@example/db"));
    assert!(pending.calls.is_empty());
    assert!(pending.matched_factory_names.is_empty());
    assert!(pending.matched_type_names.is_empty());
    // An unlisted import is retained only as a diagnostic ownership candidate.
    assert_eq!(pending.pending_relative.candidates.len(), 3);
    assert!(pending.pending_relative.candidates.iter().any(|candidate| {
        candidate.imported_name == "other" && !candidate.factory && !candidate.type_import
    }));
    assert_eq!(pending.pending_relative.calls.len(), 9);
    assert!(pending.pending_relative.candidates.iter().any(|candidate| {
        candidate.imported_name == "openTransaction" && candidate.factory && !candidate.type_import
    }));
    assert!(pending.pending_relative.candidates.iter().any(|candidate| {
        candidate.imported_name == "TxExecutor" && !candidate.factory && candidate.type_import
    }));
    let recorded: Vec<_> = pending
        .pending_relative
        .calls
        .iter()
        .filter_map(|call| call.call.sql_text.as_deref())
        .map(|sql| sql.trim_start_matches("SELECT id FROM "))
        .collect();
    assert_eq!(
        recorded,
        [
            "relative_pending",
            "relative_member_factory",
            "relative_member_alias",
            "relative_plain",
            "relative_typed",
            "relative_member_type",
            "relative_member_type_alias",
            "relative_union",
            "relative_inline"
        ]
    );
    let both = EmbeddedSqlOptions::configured("@example/db", &[]).with_scoped_executors(
        &["openTransaction".into()],
        &["openTransaction".into(), "TxExecutor".into()],
    );
    let flagged = extract("scoped-relative-pending.ts", &both);
    assert!(flagged.pending_relative.candidates.iter().any(|candidate| {
        candidate.imported_name == "openTransaction" && candidate.factory && candidate.type_import
    }));
}

#[test]
fn relative_member_escapes_retain_unanalyzable_pending_calls() {
    let mut pending = extract("relative-member-escape.ts", &scoped("@example/db"));
    assert_eq!(pending.pending_relative.calls.len(), 3);
    assert!(pending.pending_relative.calls[..2]
        .iter()
        .all(|call| call.call.is_unanalyzable()));
    assert_eq!(
        pending.pending_relative.calls[2].call.sql_text.as_deref(),
        Some("SELECT direct relative")
    );
    let root = PathBuf::from("/virtual/db");
    project_relative_scoped_facts(&mut pending, "", Some(&root), |specifier| {
        assert_eq!(specifier, "../transaction");
        Some(root.join("src/transaction.ts"))
    });
    assert_eq!(bodies(&pending), ["SELECT direct relative"]);
    assert_eq!(pending.calls.len(), 3);
    assert!(
        pending.undeclared_executor_types.is_empty(),
        "even unanalyzable SQL retains its proven receiver"
    );
}

#[test]
fn projecting_a_saved_relative_import_keeps_only_files_inside_the_package() {
    let mut pending = extract("scoped-relative-pending.ts", &scoped("@example/db"));
    let root = PathBuf::from("/virtual/db");
    project_relative_scoped_facts(&mut pending, "", Some(&root), |specifier| {
        assert_eq!(specifier, "../transaction");
        Some(root.join("src/transaction.ts"))
    });
    assert_eq!(pending.calls.len(), 9);
    assert!(
        pending.undeclared_executor_types.is_empty(),
        "resolved relative receiver proof must supersede its provisional diagnostic"
    );
    assert_eq!(
        bodies(&pending),
        [
            "relative_pending",
            "relative_member_factory",
            "relative_member_alias",
            "relative_plain",
            "relative_typed",
            "relative_member_type",
            "relative_member_type_alias",
            "relative_union",
            "relative_inline"
        ]
    );
    assert_eq!(pending.matched_factory_names, ["openTransaction"]);
    assert_eq!(pending.matched_type_names, ["TxExecutor"]);

    let mut outside = extract("scoped-relative-pending.ts", &scoped("@example/db"));
    project(
        &mut outside,
        Some(&root),
        Some(PathBuf::from("/virtual/other/transaction.ts")),
    );
    assert!(outside.calls.is_empty());
    assert!(outside.matched_factory_names.is_empty());
}

#[test]
fn an_empty_specifier_scans_relative_imports_immediately() {
    let facts = extract("scoped-relative-any-module.ts", &scoped(""));
    assert_eq!(bodies(&facts), ["relative_any"]);
    assert!(facts.pending_relative.candidates.is_empty());
    assert_eq!(facts.matched_factory_names, ["openTransaction"]);
}

#[test]
fn subpath_imports_stay_confirmed_and_carry_no_relative_candidates() {
    let facts = extract("scoped-subpath-imports.ts", &scoped("@example/db"));
    assert_eq!(
        bodies(&facts),
        ["subpath_factory", "subpath_type", "subpath_inline_type"]
    );
    assert!(facts.pending_relative.candidates.is_empty());
    assert!(facts.pending_relative.calls.is_empty());
}

#[test]
fn mixed_confirmed_and_relative_calls_keep_source_order() {
    let options = &scoped("@example/db");
    let extracted = extract("scoped-relative-mixed.ts", options);
    assert_eq!(bodies(&extracted), ["confirmed_first"]);
    assert_eq!(extracted.pending_relative.confirmed_order.len(), 1);
    assert_eq!(extracted.pending_relative.calls.len(), 1);

    let mut kept = extracted.clone();
    project(
        &mut kept,
        Some(Path::new("/pkg")),
        Some(PathBuf::from("/pkg/transaction.ts")),
    );
    assert_eq!(bodies(&kept), ["confirmed_first", "relative_second"]);

    let mut dropped = extracted;
    project(
        &mut dropped,
        Some(Path::new("/pkg")),
        Some(PathBuf::from("/other/transaction.ts")),
    );
    assert_eq!(bodies(&dropped), ["confirmed_first"]);
}

#[test]
fn forwarded_wrapper_keeps_relative_source_order_without_body_duplicate() {
    let mut facts = extract("forwarded-relative-order.ts", &scoped("@example/db"));
    assert_eq!(facts.calls.len(), 1);
    assert_eq!(bodies(&facts), ["SELECT confirmed_first"]);
    assert_eq!(facts.pending_relative.confirmed_order.len(), 1);
    assert_eq!(facts.pending_relative.calls.len(), 1);

    project(
        &mut facts,
        Some(Path::new("/pkg")),
        Some(PathBuf::from("/pkg/transaction.ts")),
    );
    assert_eq!(facts.calls.len(), 2);
    assert_eq!(
        bodies(&facts),
        ["SELECT confirmed_first", "SELECT relative_second"]
    );
}

#[test]
fn local_and_imported_helpers_require_relative_callback_owner() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-lock-written-rows-only/fixture/transported-executors",
    );
    let path = fixture.join("locks.mts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["runWithTransaction".into()], &[]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let is_local_helper_lock = |call: &EmbeddedSqlCall| {
        call.lock_helper
            .as_ref()
            .is_some_and(|helper| helper.0 == "lockLocally")
    };
    assert_eq!(
        facts
            .pending_relative
            .calls
            .iter()
            .filter(|pending| is_local_helper_lock(&pending.call))
            .count(),
        2
    );
    let imported_count = |facts: &EmbeddedSqlFileFacts| {
        facts
            .imported_lock_helpers
            .iter()
            .filter(|invocation| invocation.name == "finishTransaction")
            .count()
    };
    assert_eq!(imported_count(&facts), 2);

    let root = Path::new("/configured-package");
    let mut absent = facts.clone();
    project_relative_scoped_facts(&mut absent, &source, None, |_| panic!("resolver called"));
    let mut rejected = facts.clone();
    project_relative_scoped_facts(&mut rejected, &source, Some(root), |_| {
        Some(PathBuf::from("/another-package/helpers.mts"))
    });
    for unproven in [absent, rejected] {
        assert!(!unproven.calls.iter().any(is_local_helper_lock));
        assert_eq!(imported_count(&unproven), 0);
    }

    let mut accepted = facts;
    project_relative_scoped_facts(&mut accepted, &source, Some(root), |_| {
        Some(root.join("helpers.mts"))
    });
    assert_eq!(
        accepted
            .calls
            .iter()
            .filter(|call| is_local_helper_lock(call))
            .count(),
        2
    );
    assert_eq!(imported_count(&accepted), 2);
}

#[test]
fn deferred_query_does_not_prove_relative_callback_membership() {
    let mut options = scoped("@example/db");
    options.track_transaction_helpers = true;
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("relative-deferred.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let deferred: Vec<_> = facts
        .pending_relative
        .calls
        .iter()
        .filter(|call| {
            call.call.sql_text.as_deref() == Some("SELECT id FROM deferred_items FOR UPDATE")
        })
        .collect();
    assert_eq!(deferred.len(), 1, "{facts:#?}");
    assert!(!deferred[0].call.executor_transaction_known, "{facts:#?}");
}

#[test]
fn named_callback_keeps_factory_proof() {
    let mut options = scoped("@example/db");
    options.track_transaction_helpers = true;
    let root = crate::test_support::fixture_root("postgres-transaction-callbacks");
    let path = root.join("relative-named.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert!(facts.calls.is_empty());
    project(&mut facts, Some(&root), Some(root.join("transaction.ts")));
    assert_eq!(sqls(&facts), ["TRUNCATE named_callback"]);
    assert!(facts.unproven_member_queries.is_empty());
}

#[test]
fn relative_mixed_unions_need_independent_factory_proof() {
    let mut options = scoped("@example/db");
    options.track_transaction_helpers = true;
    let root = crate::test_support::fixture_root("postgres-transaction-callbacks");
    let path = root.join("relative-mixed.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);
    project(&mut facts, Some(&root), Some(root.join("transaction.ts")));
    assert_eq!(sqls(&facts), ["TRUNCATE factory_callback"]);
    assert_eq!(facts.unproven_member_queries.len(), 2);
}

#[test]
fn mixed_callback_uses_factory_transaction_for_both_statements() {
    let mut options = scoped("@example/db");
    options.track_transaction_helpers = true;
    let root = crate::test_support::fixture_root("postgres-transaction-callbacks");
    let path = root.join("relative-mixed-lock.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut facts = extract_embedded_sql_from_source(&path, &source, &options);
    let mut outside = facts.clone();
    project(
        &mut outside,
        Some(&root),
        Some(root.parent().unwrap().join("other.ts")),
    );
    assert!(outside.calls.is_empty());
    project(&mut facts, Some(&root), Some(root.join("transaction.ts")));
    assert_eq!(facts.calls.len(), 2);
    let id = facts.calls[0].transaction_id.expect("factory transaction");
    assert!(facts
        .calls
        .iter()
        .all(|call| call.transaction_id == Some(id) && call.executor_transaction_known));
}
