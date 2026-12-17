use super::{claims_lock_name, single_query_lock_callers, statement_claims_stale_lock, CallerSite};
use no_mistakes_postgres_engine::embedded::{extract_embedded_sql_from_source, EmbeddedSqlCall};
use no_mistakes_postgres_engine::statements::extract_sql_statement_facts_for_embedded_call;
use no_mistakes_postgres_engine::EmbeddedSqlOptions;
use no_mistakes_postgres_sql::statements::extract_sql_variant_statement_facts;
use std::path::Path;

#[test]
fn claims_lock_name_respects_word_boundaries() {
    for matching in [
        "lock",
        "lockParent",
        "SQLLockProject",
        "LOCKRow",
        "acquireLock",
        "lock_row",
        "LOCK_ROW",
        "db.lockQuery",
    ] {
        assert!(claims_lock_name(matching), "expected match for {matching}");
    }
    for non_matching in [
        "query",
        "clock",
        "clockCheck",
        "blockUser",
        "unlockUser",
        "deadlockSafe",
        "lockedRows",
        "readLocks",
        "LOCKED_ROWS",
        "LOCKSMITH",
        "LOCKS",
    ] {
        assert!(
            !claims_lock_name(non_matching),
            "expected no match for {non_matching}"
        );
    }
}

#[test]
fn single_query_lock_callers_requires_exactly_one_query_per_function_offset() {
    let sites = [
        CallerSite {
            call_offset: 10,
            caller_name: "lockProject",
            caller_offset: 1,
            direct: true,
        },
        CallerSite {
            call_offset: 20,
            caller_name: "lockThenWrite",
            caller_offset: 15,
            direct: true,
        },
        CallerSite {
            call_offset: 30,
            caller_name: "lockThenWrite",
            caller_offset: 15,
            direct: true,
        },
        CallerSite {
            call_offset: 40,
            caller_name: "lockRecord",
            caller_offset: 35,
            direct: true,
        },
        CallerSite {
            call_offset: 50,
            caller_name: "lockRecord",
            caller_offset: 45,
            direct: true,
        },
        CallerSite {
            call_offset: 60,
            caller_name: "readProject",
            caller_offset: 55,
            direct: true,
        },
        CallerSite {
            call_offset: 70,
            caller_name: "lockAccount",
            caller_offset: 65,
            direct: false,
        },
        CallerSite {
            call_offset: 75,
            caller_name: "lockAccount",
            caller_offset: 65,
            direct: true,
        },
        CallerSite {
            call_offset: 80,
            caller_name: "lockWithUnlockedCallback",
            caller_offset: 78,
            direct: false,
        },
        CallerSite {
            call_offset: 85,
            caller_name: "lockWithUnlockedCallback",
            caller_offset: 78,
            direct: true,
        },
    ];
    let selected = single_query_lock_callers(
        sites,
        [
            (10, false),
            (20, false),
            (30, false),
            (40, false),
            (50, false),
            (60, false),
            (70, true),
            (75, false),
            (80, false),
            (85, false),
        ],
    );
    assert_eq!(
        selected.into_iter().collect::<Vec<_>>(),
        vec![10, 40, 50, 85]
    );
}

#[test]
fn statement_claims_stale_lock_detects_unlocked_claims_and_accepts_locks() {
    let call_for = |callee: &str, sql: &str| EmbeddedSqlCall {
        callee: callee.to_string(),
        sql_text: Some(sql.to_string()),
        ..Default::default()
    };

    let unlocked_annotation = call_for("query", "/* lockParent */ SELECT id FROM parents");
    let facts = extract_sql_statement_facts_for_embedded_call(&unlocked_annotation).unwrap();
    assert!(statement_claims_stale_lock(
        &unlocked_annotation,
        &facts,
        false
    ));

    let unlocked_callee = call_for("lockQuery", "SELECT id FROM parents");
    let facts = extract_sql_statement_facts_for_embedded_call(&unlocked_callee).unwrap();
    assert!(statement_claims_stale_lock(&unlocked_callee, &facts, false));

    // A forwarded callee qualifies the method with the executor identity for
    // pairing; the receiver names the executor, so a lock-named namespace or
    // alias must not claim a lock for a neutral method.
    let qualified_neutral = call_for("lock.query", "SELECT id FROM parents");
    let facts = extract_sql_statement_facts_for_embedded_call(&qualified_neutral).unwrap();
    assert!(!statement_claims_stale_lock(
        &qualified_neutral,
        &facts,
        false
    ));

    let qualified_lock_method = call_for("db.lockQuery", "SELECT id FROM parents");
    let facts = extract_sql_statement_facts_for_embedded_call(&qualified_lock_method).unwrap();
    assert!(statement_claims_stale_lock(
        &qualified_lock_method,
        &facts,
        false
    ));

    let unlocked_owner = call_for("query", "SELECT id FROM parents");
    let facts = extract_sql_statement_facts_for_embedded_call(&unlocked_owner).unwrap();
    assert!(statement_claims_stale_lock(&unlocked_owner, &facts, true));
    assert!(!statement_claims_stale_lock(&unlocked_owner, &facts, false));

    for locked_sql in [
        "/* lockParent */ SELECT id FROM parents FOR UPDATE",
        "/* lockParent */ LOCK TABLE parents IN SHARE MODE",
        "/* lockParent */ SELECT pg_advisory_xact_lock($1)",
        "/* lockParent */ SELECT pg_catalog.pg_advisory_lock(1)",
        "/* lockParent */ SELECT * FROM pg_advisory_xact_lock(1)",
    ] {
        let locked_call = call_for("query", locked_sql);
        let facts = extract_sql_statement_facts_for_embedded_call(&locked_call).unwrap();
        assert!(
            !statement_claims_stale_lock(&locked_call, &facts, true),
            "{locked_sql}"
        );
    }

    let mut locked_helper = call_for(
        "lockHelper",
        "/* lockParent */ SELECT id FROM parents FOR UPDATE",
    );
    locked_helper.lock_helper = Some(Box::new(("lockHelper".to_string(), 3)));
    let facts = extract_sql_statement_facts_for_embedded_call(&locked_helper).unwrap();
    assert!(!statement_claims_stale_lock(&locked_helper, &facts, true));

    let options = EmbeddedSqlOptions::configured("@example/db", &["query".to_string()]);
    let embedded = extract_embedded_sql_from_source(
        Path::new("src/query.ts"),
        "import { query } from '@example/db'; query(cond ? '/* lockPair */ SELECT 1' : '/* readPair */ SELECT 2');",
        &options,
    );
    let variant_call = &embedded.calls[0];
    let mut variant_facts =
        extract_sql_variant_statement_facts("/* lockPair */ SELECT 1", true, &[]);
    variant_facts.variant_locations = Some(Default::default());
    assert!(statement_claims_stale_lock(
        variant_call,
        &variant_facts,
        false
    ));

    for unexecuted_lock in [
        "/* lockUnusedCte */ WITH unused AS (SELECT id FROM parents FOR UPDATE) SELECT 1",
        "/* lockUnusedCte */ WITH unused AS (SELECT pg_advisory_xact_lock(1)) SELECT 1",
        "/* lockPrepared */ PREPARE p AS SELECT pg_advisory_xact_lock(1)",
    ] {
        let unexecuted_call = call_for("query", unexecuted_lock);
        let facts = extract_sql_statement_facts_for_embedded_call(&unexecuted_call).unwrap();
        assert!(
            statement_claims_stale_lock(&unexecuted_call, &facts, false),
            "{unexecuted_lock}"
        );
    }

    let mut unlocked_helper = call_for("lockUser", "/* lockUser */ SELECT 1");
    unlocked_helper.lock_helper = Some(Box::new(("lockUser".to_string(), 2)));
    let unlocked_facts = extract_sql_statement_facts_for_embedded_call(&unlocked_helper).unwrap();
    assert!(!statement_claims_stale_lock(
        &unlocked_helper,
        &unlocked_facts,
        false
    ));
    assert!(statement_claims_stale_lock(
        &unlocked_helper,
        &unlocked_facts,
        true
    ));

    for unlock_sql in [
        "SELECT pg_advisory_unlock(1)",
        "SELECT pg_advisory_unlock_shared(1)",
        "SELECT pg_catalog.pg_advisory_unlock_all()",
    ] {
        let unlock_call = call_for("releaseLock", unlock_sql);
        let unlock_facts = extract_sql_statement_facts_for_embedded_call(&unlock_call).unwrap();
        assert!(
            !statement_claims_stale_lock(&unlock_call, &unlock_facts, true),
            "{unlock_sql}"
        );
    }
}
