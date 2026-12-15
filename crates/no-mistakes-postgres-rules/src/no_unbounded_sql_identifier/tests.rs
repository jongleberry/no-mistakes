use super::*;

#[test]
fn complete_statement_prefixes_retain_the_enclosing_query_context() {
    for sql in [
        "SELECT 1",
        "SELECT id FROM items WHERE (expires_at < $1",
        "WITH selected AS (SELECT id FROM items WHERE expires_at < $1",
        "SELECT (SELECT id FROM items WHERE (expires_at < $1",
        "SELECT coalesce(1",
        "SELECT coalesce(1) FROM items WHERE (expires_at < $1",
        "CREATE TABLE orders (id int)",
        "VALUES (1)",
    ] {
        assert!(complete_prefix(sql), "{sql}");
    }
}

#[test]
fn an_empty_parse_is_not_a_closed_statement() {
    assert!(!statement_is_closed(&[]));
}

#[test]
fn required_or_unrecoverable_prefixes_do_not_allow_masking() {
    for sql in [
        "",
        "SELECT",
        "SELECT id FROM",
        "SELECT coalesce(",
        "SELECT first,",
        "SELECT id FROM (",
        "SELECT 1 ) broken",
        "SELECT bad(, value",
        "SELECT 'unterminated",
    ] {
        assert!(!complete_prefix(sql), "{sql}");
    }
}

#[test]
fn masks_only_proven_siblings_and_preserves_original_ordinals() {
    let sql = "SELECT id FROM sql_placeholder_1 WHERE id < $1 sql_placeholder_2";
    assert_eq!(
        mask(sql, &[false, true]).as_deref(),
        Some("SELECT id FROM sql_placeholder_1 WHERE id < $1 /* sql_placeholder_2 */")
    );
    assert_eq!(mask(sql, &[true, false]).as_deref(), Some(sql));
    assert_eq!(mask("SELECT 1", &[]).as_deref(), Some("SELECT 1"));
}

#[test]
fn refuses_unaligned_or_ambiguous_markers() {
    for sql in [
        "SELECT sql_placeholder_",
        "SELECT sql_placeholder_0",
        "SELECT sql_placeholder_3",
        "SELECT sql_placeholder_99999999999999999999999999999",
        "SELECT sql_placeholder_1",
        "SELECT sql_placeholder_1, sql_placeholder_2, sql_placeholder_2",
    ] {
        assert_eq!(mask(sql, &[false, true]), None, "{sql}");
    }
}

use no_mistakes_ts_facts::extract::{
    FiniteIdentifierGuard, GuardKind, GuardSubject, ValueBinding, ValueExpression, ValueFlowFacts,
};
use subjects::{guard_subject_holds, written_since};
#[test]
fn guard_subject_matches_only_the_same_binding() {
    let binding = ValueBinding {
        immutable: true,
        owner: None,
        name: "table".to_string(),
        scope: 1,
        declared_at: 4,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::Unknown,
    };
    let flow = ValueFlowFacts::default();
    let holds = |binding, subject| {
        guard_subject_holds(&flow, binding, "table", 1, &identifier_guard(Some(subject)))
    };
    assert!(holds(
        Some(&binding),
        GuardSubject::Binding {
            scope: 1,
            declared_at: 4,
        },
    ));
    assert!(!holds(
        Some(&binding),
        GuardSubject::Binding {
            scope: 1,
            declared_at: 9,
        },
    ));
    assert!(!holds(
        Some(&binding),
        GuardSubject::Binding {
            scope: 2,
            declared_at: 4,
        },
    ));
    assert!(!holds(
        None,
        GuardSubject::Binding {
            scope: 1,
            declared_at: 4,
        },
    ));
    let anonymous = identifier_guard(None);
    assert!(!guard_subject_holds(
        &flow,
        Some(&binding),
        "table",
        1,
        &anonymous,
    ));
    assert!(!written_since(&flow, &anonymous, 10));
}

fn identifier_guard(subject: Option<GuardSubject>) -> FiniteIdentifierGuard {
    FiniteIdentifierGuard {
        context: None,
        name: "table".to_string(),
        members: Vec::new(),
        from: 0,
        until: 20,
        kind: GuardKind::Assertion {
            callee: "assertWhitelistedSqlIdentifier".to_string(),
            argument: 0,
            call: 0,
        },
        subject,
    }
}
