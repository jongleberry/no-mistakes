use super::{
    extract_embedded_sql_from_source, EmbeddedSqlFileFacts, EmbeddedSqlOptions, TrustedSqlTag,
};

fn calls(case: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
    let path = crate::test_support::rule_fixture_root("postgres-no-offset")
        .join("issue-3351")
        .join(case)
        .join("index.ts");
    extract_embedded_sql_from_source(&path, &std::fs::read_to_string(&path).unwrap(), options)
}

fn source_calls(source: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
    extract_embedded_sql_from_source(std::path::Path::new("forwarded.ts"), source, options)
}

#[test]
fn function_parameter_forwarding_recovers_exact_caller_sql() {
    let facts = source_calls(
        r#"import { read } from "db";
function forward(tx, statement) { return tx(statement); }
forward(read, "SELECT 1");
forward(read, "SELECT 2");
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.callee.as_str(), call.sql_text.as_deref(), call.line))
        .collect();
    assert_eq!(
        found,
        [
            ("forward", Some("SELECT 1"), 3),
            ("forward", Some("SELECT 2"), 4),
        ]
    );
}

#[test]
fn invalid_parameter_executor_adds_no_application() {
    let facts = source_calls(
        r#"import * as client from "db";
function forward(tx, statement) { return tx(statement); }
forward(client, "SELECT 1");
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert!(facts.calls.is_empty(), "{facts:#?}");
}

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
fn reflect_forwarding_recovers_sql_only_for_selected_methods() {
    let source = r#"import * as client from "db";
function proxy(...args) { return Reflect.apply(client.read, client, args); }
proxy("SELECT 1");
"#;
    let selected = source_calls(source, &EmbeddedSqlOptions::configured("db", &[]));
    assert_eq!(selected.calls.len(), 1, "{selected:#?}");
    assert_eq!(selected.calls[0].callee, "proxy");
    assert_eq!(selected.calls[0].sql_text.as_deref(), Some("SELECT 1"));
    let excluded = source_calls(
        source,
        &EmbeddedSqlOptions::configured("db", &[]).with_exclude_executor_names(&["read".into()]),
    );
    assert_eq!(excluded.calls.len(), 1, "{excluded:#?}");
    assert_eq!(excluded.calls[0].callee, "client.read");
    assert_eq!(excluded.calls[0].line, 2);
    assert!(excluded.calls[0].is_unanalyzable());
}

#[test]
fn direct_forwarding_preserves_query_arguments() {
    let facts = calls("forwarding", &EmbeddedSqlOptions::configured("pg", &[]));
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.callee.as_str(), call.sql_text.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            ("same", Some("SELECT 1")),
            ("renamed", Some("SELECT 2")),
            ("extra", Some("SELECT 3")),
            ("functionForm", Some("SELECT 4")),
            ("one", Some("SELECT 5")),
            ("same", Some("SELECT 6 OFFSET 1")),
            ("blockArrow", Some("SELECT 7")),
            ("blockFunction", Some("SELECT 8")),
        ]
    );
}

#[test]
fn non_forwarding_wrappers_remain_unresolved() {
    let facts = calls("non-forwarding", &EmbeddedSqlOptions::configured("pg", &[]));
    for name in [
        "transformed",
        "reordered",
        "dropped",
        "spread",
        "defaulted",
        "shadowed",
        "mutable",
        "droppedMiddle",
        "namedShadow",
        "awaited",
        "withEffect",
    ] {
        assert!(
            !facts
                .calls
                .iter()
                .any(|call| call.callee == name && call.sql_text.is_some()),
            "{name}: {facts:?}"
        );
    }
    for line in [2, 3, 4, 5, 6, 8, 9, 11, 12] {
        assert!(
            facts
                .calls
                .iter()
                .any(|call| call.line == line && call.is_unanalyzable()),
            "line {line}: {facts:?}"
        );
    }
}

#[test]
fn configured_transaction_import_forwards_sql_and_binds() {
    let facts = calls(
        "transaction",
        &EmbeddedSqlOptions::configured("db-lib", &["transaction".into()]).with_trusted_sql_tags(
            &[TrustedSqlTag {
                module: "db-lib".into(),
                name: "sql".into(),
            }],
        ),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.callee.as_str(), call.sql_text.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            ("q", Some("UPDATE items SET a = 1 WHERE id = $1")),
            ("withExtra", Some("UPDATE items SET a = 2 WHERE id = $1")),
        ]
    );
}

#[test]
fn duplicate_function_parameter_cannot_prove_forwarding() {
    let facts = calls("duplicate", &EmbeddedSqlOptions::configured("pg", &[]));
    assert!(
        facts
            .calls
            .iter()
            .any(|call| call.line == 2 && call.is_unanalyzable()),
        "{facts:?}"
    );
    assert!(
        !facts
            .calls
            .iter()
            .any(|call| call.callee == "duplicate" && call.sql_text.is_some()),
        "{facts:?}"
    );
}

#[test]
fn destructured_formal_keeps_original_unknown_executor_call() {
    let facts = calls("destructured", &EmbeddedSqlOptions::configured("pg", &[]));
    assert!(
        facts
            .calls
            .iter()
            .any(|call| call.line == 2 && call.is_unanalyzable()),
        "{facts:?}"
    );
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
