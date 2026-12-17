use super::{
    extract_embedded_sql_from_source, EmbeddedSqlFileFacts, EmbeddedSqlOptions, TrustedSqlTag,
};

pub(super) fn calls(case: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
    let path = crate::test_support::rule_fixture_root("postgres-no-offset")
        .join("issue-3351")
        .join(case)
        .join("index.ts");
    extract_embedded_sql_from_source(&path, &std::fs::read_to_string(&path).unwrap(), options)
}

pub(super) fn source_calls(source: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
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
        [("read", Some("SELECT 1"), 3), ("read", Some("SELECT 2"), 4),]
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
fn executor_argument_mutations_apply_before_the_sql_slot_is_read() {
    // Arguments evaluate left to right: the append inside the conditional
    // executor runs before the SQL slot reads `q`, so the proven SQL must
    // include the mutation rather than the pre-append snapshot.
    let facts = source_calls(
        r#"import { query, sql } from "db";
function forward(tx, q, values) { return tx(q, values); }
const q = sql`SELECT 1`;
forward(q.append(sql` OFFSET 1`) ? query : query, q, []);
"#,
        &EmbeddedSqlOptions::configured("db", &[]).with_trusted_sql_tags(&[TrustedSqlTag {
            module: "db".into(),
            name: "sql".into(),
        }]),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| call.sql_text.as_deref())
        .collect();
    assert_eq!(found, [Some("SELECT 1 OFFSET 1")]);
}
