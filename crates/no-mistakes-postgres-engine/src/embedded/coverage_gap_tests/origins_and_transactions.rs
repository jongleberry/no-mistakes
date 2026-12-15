use super::{
    calls_in, extract, extract_embedded_sql_from_source, fixture, only, project, read_fixture,
    source, sqls, EmbeddedSqlOptions,
};
use std::collections::BTreeSet;

#[test]
fn coverage_gap_exact_origins_fail_closed() {
    let (source, on) = project("coverage-gap-origins.ts", true);
    let (_, off) = project("coverage-gap-origins.ts", false);
    let literal = only(&source, &on, "literalQuery");
    assert_eq!(literal.sql_text.as_deref(), Some("SELECT 2"));
    assert!(!literal.sql_source_offsets.is_empty());
    assert!(only(&source, &off, "literalQuery")
        .sql_source_offsets
        .is_empty());
    let missing = only(&source, &on, "missingBinding");
    assert!(missing.sql_text.is_none() || missing.is_unanalyzable());
    assert!(missing.sql_source_offsets.is_empty());
    let identified = only(&source, &on, "throughIdentifier");
    assert_eq!(identified.sql_text.as_deref(), Some("SELECT 1"));
    let initializer = source.find("SELECT 1").unwrap() as u32;
    assert_eq!(identified.sql_source_offsets.first(), Some(initializer));
    assert!(only(&source, &off, "throughIdentifier")
        .sql_source_offsets
        .is_empty());
    let broken = only(&source, &on, "brokenHole");
    assert!(broken.is_unanalyzable() || broken.sql_source_offsets.is_empty());
}

#[test]
fn coverage_gap_transaction_arms_and_lock_helpers() {
    let (path, text) = source("coverage-gap-transactions.ts");
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&path, &text, &options);
    let arm = |name: &str| calls_in(&text, &facts, name);
    let taken_true = arm("takenTrue");
    assert!(
        taken_true.iter().any(|call| call
            .sql_text
            .as_deref()
            .is_some_and(|sql| sql.contains("SELECT 1"))),
        "{taken_true:#?}"
    );
    assert!(
        taken_true.iter().all(|call| call.transaction_id.is_some()),
        "{taken_true:#?}"
    );
    let taken_false = arm("takenFalse");
    assert!(
        taken_false.iter().any(|call| call
            .sql_text
            .as_deref()
            .is_some_and(|sql| sql.contains("SELECT 2"))),
        "{taken_false:#?}"
    );
    assert!(
        taken_false.iter().all(|call| call.transaction_id.is_some()),
        "{taken_false:#?}"
    );
    let thrown = arm("unknownThrow");
    assert!(!thrown.is_empty(), "{thrown:#?}");
    assert!(thrown.iter().all(|call| call.transaction_id.is_some()));
    let else_thrown = arm("unknownElseThrow");
    assert!(!else_thrown.is_empty(), "{else_thrown:#?}");
    assert!(else_thrown.iter().all(|call| call.transaction_id.is_some()));
    let joined = arm("unknownJoin");
    assert!(joined.len() >= 2, "{joined:#?}");
    assert!(joined.iter().all(|call| call.transaction_id.is_some()));
    assert_eq!(joined[0].transaction_id, joined[1].transaction_id);
    let helpers: BTreeSet<_> = facts.lock_helper_summaries.keys().cloned().collect();
    assert!(helpers.contains("goodLock"), "{helpers:?}");
    assert!(helpers.contains("callableLock"), "{helpers:?}");
    assert!(!helpers.contains("missingSql"), "{helpers:?}");
    assert!(!helpers.contains("missingArgument"), "{helpers:?}");
}

#[test]
fn coverage_gap_each_rows_and_parameter_appends() {
    let (_, facts) = extract("coverage-gap-each.ts");
    let published: BTreeSet<_> = facts.calls.iter().flat_map(sqls).collect();
    assert!(
        published.contains("SELECT orders") && published.contains("SELECT accounts"),
        "finite rows publish both mapped statements: {published:?}"
    );
    assert!(facts.calls.len() >= 4, "{:?}", facts.calls);

    let path = fixture("coverage-gap-builders.ts");
    let source = read_fixture("coverage-gap-builders.ts");
    let facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    let intrinsic = extract("coverage-gap-intrinsics.ts").1;
    assert!(
        !intrinsic.calls.is_empty(),
        "intrinsic declarations must still leave the query call"
    );
    assert!(
        facts.calls.len() >= 3,
        "each write is visited: {:?}",
        facts.calls.len()
    );
    assert!(
        facts
            .calls
            .iter()
            .any(|call| call.sql_text.is_none() || call.is_unanalyzable()),
        "an append without a fragment abstains: {:#?}",
        facts.calls
    );
}
