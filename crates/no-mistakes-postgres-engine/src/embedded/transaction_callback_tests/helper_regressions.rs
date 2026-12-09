use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn nested_query_option_receiver_exemption_survives_repeated_scans() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("nested-query-options.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_executor_option_properties(&["transaction".into()])
        .with_transaction_executor_types(&["TransactionQuery".into()]);
    options.track_transaction_helpers = true;

    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(calls[0].executor_transaction_known, "{calls:?}");
    assert!(calls[1].executor_transaction_known, "{calls:?}");
    assert!(!calls[2].executor_transaction_known, "{calls:?}");
}

#[test]
fn sql_free_helper_can_return_a_local_constant() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-local-constant.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["transaction".into()], &[]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].executor_transaction_known, "{calls:?}");
}

#[test]
fn local_helper_receiver_uses_identity_at_argument_evaluation() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-receiver-reassignment.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_transaction_executor_types(&["TransactionQuery".into()]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    let projected = calls
        .iter()
        .find(|call| {
            call.sql_text.as_deref() == Some("SELECT id FROM users WHERE id = 7 FOR UPDATE")
        })
        .expect("projected local helper lock");
    assert!(!projected.executor_transaction_known, "{projected:?}");
    assert!(projected.transaction_id.is_none(), "{projected:?}");

    let member = calls
        .iter()
        .find(|call| {
            call.sql_text.as_deref() == Some("SELECT id FROM members WHERE id = 7 FOR UPDATE")
        })
        .expect("projected member helper lock");
    assert!(!member.executor_transaction_known, "{member:?}");
    assert!(member.transaction_id.is_none(), "{member:?}");
}

#[test]
fn scalar_local_shadows_imported_executor_in_helper() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-shadowed-scalar.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["transaction".into()], &[])
        .with_executor_option_properties(&["transaction".into()]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT id FROM shadowed_scalar_control")
    );
}

#[test]
fn scalar_return_requires_earlier_declaration() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-late-scalar.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["transaction".into()], &[]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT id FROM users WHERE id = 7 FOR UPDATE")
    );
}

#[test]
fn scalar_local_shadows_sql_tag_in_helper() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("helper-shadowed-tag.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["transaction".into()], &[])
        .with_executor_option_properties(&["transaction".into()])
        .with_trusted_sql_tags(&[crate::options::TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        }]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls.iter().all(|call| call.lock_helper.is_none()),
        "{calls:?}"
    );
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT id FROM shadowed_tag_control")
    );
}
