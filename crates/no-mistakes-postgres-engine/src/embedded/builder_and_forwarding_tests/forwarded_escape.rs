use super::forwarded_wrappers::{calls, source_calls};
use super::EmbeddedSqlOptions;

#[test]
fn escaped_parameter_forwarder_keeps_proven_caller_credit() {
    let facts = source_calls(
        r#"import { read } from "db";
declare function other(value: unknown): void;
function forward(tx, statement) { return tx(statement); }
forward(read, "SELECT 1");
other(forward);
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.callee.as_str(), call.sql_text.as_deref(), call.line))
        .collect();
    assert_eq!(found, [("forward", Some("SELECT 1"), 4)], "{facts:#?}");
}

#[test]
fn earlier_call_keeps_unknown_executor_obligation() {
    for case in ["early-call", "early-alias", "early-member"] {
        let facts = calls(case, &EmbeddedSqlOptions::configured("pg", &[]));
        let line = if case == "early-alias" { 6 } else { 5 };
        assert!(
            facts
                .calls
                .iter()
                .any(|call| call.line == line && call.is_unanalyzable()),
            "{case}: {facts:?}"
        );
    }
}

#[test]
fn later_escapes_keep_original_unknown_executor_calls() {
    let facts = calls("later-escapes", &EmbeddedSqlOptions::configured("pg", &[]));
    for line in [2, 8, 12, 15] {
        assert!(
            facts
                .calls
                .iter()
                .any(|call| call.line == line && call.is_unanalyzable()),
            "line {line}: {facts:?}"
        );
    }
}
