use super::tests::{fixture, read_fixture};
use super::{extract_embedded_sql_from_source, EmbeddedSqlKind, EmbeddedSqlOptions};

mod aliases_branches;
mod aliases_indirect_writes;
mod aliases_namespace;
mod diagnostics;

struct Site<'a> {
    line: u32,
    expression: &'a str,
    sql: Option<&'a str>,
    kind: EmbeddedSqlKind,
}

fn site(line: u32, expression: &'static str, sql: Option<&'static str>) -> Site<'static> {
    Site {
        line,
        expression,
        sql,
        kind: if sql.is_some() {
            EmbeddedSqlKind::Inline
        } else {
            EmbeddedSqlKind::Dynamic
        },
    }
}

fn scoped_options() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@example/db", &[])
        .with_scoped_executors(&["openTransaction".into()], &["TxExecutor".into()])
}

fn assert_sites(name: &str, options: &EmbeddedSqlOptions, expected: &[Site<'_>]) {
    let source = read_fixture(name);
    let facts = extract_embedded_sql_from_source(&fixture(name), &source, options);
    assert_eq!(facts.calls.len(), expected.len(), "{name}: {facts:?}");
    assert_eq!(
        facts.call_spans.len(),
        expected.len(),
        "{name}: missing spans"
    );
    let mut sites = facts
        .calls
        .iter()
        .zip(&facts.call_spans)
        .collect::<Vec<_>>();
    sites.sort_by_key(|(_, span)| span.0);
    for ((call, &(start, end)), expected) in sites.into_iter().zip(expected) {
        assert_eq!(
            source.get(start as usize..end as usize),
            Some(expected.expression),
            "{name}: wrong call identity"
        );
        assert_eq!(call.line, expected.line, "{name}: {}", expected.expression);
        assert_eq!(
            call.sql_text.as_deref(),
            expected.sql,
            "{name}: {}",
            expected.expression
        );
        assert_eq!(call.kind, expected.kind, "{name}: {}", expected.expression);
        if expected.kind == EmbeddedSqlKind::Dynamic {
            assert!(call.variants.is_empty() && call.is_unanalyzable());
        } else {
            assert!(!call.is_unanalyzable());
        }
    }
}

#[test]
fn unescaped_typed_and_factory_receivers_are_positive_controls() {
    assert_sites(
        "review-positive-controls.ts",
        &scoped_options(),
        &[
            Site {
                line: 5,
                expression: "tx.query('SELECT id FROM control_typed')",
                sql: Some("SELECT id FROM control_typed"),
                kind: EmbeddedSqlKind::Inline,
            },
            Site {
                line: 10,
                expression: "tx.query('SELECT id FROM control_factory')",
                sql: Some("SELECT id FROM control_factory"),
                kind: EmbeddedSqlKind::Inline,
            },
        ],
    );
}

#[test]
fn typed_and_factory_escapes_keep_literal_sql() {
    use EmbeddedSqlKind::Inline;
    assert_sites(
        "review-scoped-receivers.ts",
        &scoped_options(),
        &[
            Site {
                line: 6,
                expression: "first.query('SELECT id FROM typed_before')",
                sql: Some("SELECT id FROM typed_before"),
                kind: Inline,
            },
            Site {
                line: 9,
                expression: "first.query('SELECT id FROM typed_after')",
                sql: Some("SELECT id FROM typed_after"),
                kind: Inline,
            },
            Site {
                line: 10,
                expression: "alias.query('SELECT id FROM typed_alias_after')",
                sql: Some("SELECT id FROM typed_alias_after"),
                kind: Inline,
            },
            Site {
                line: 11,
                expression: "other.query('SELECT id FROM typed_other')",
                sql: Some("SELECT id FROM typed_other"),
                kind: Inline,
            },
            Site {
                line: 18,
                expression: "first.query('SELECT id FROM factory_before')",
                sql: Some("SELECT id FROM factory_before"),
                kind: Inline,
            },
            Site {
                line: 20,
                expression: "first.query('SELECT id FROM factory_after')",
                sql: Some("SELECT id FROM factory_after"),
                kind: Inline,
            },
            Site {
                line: 21,
                expression: "other.query('SELECT id FROM factory_other')",
                sql: Some("SELECT id FROM factory_other"),
                kind: Inline,
            },
        ],
    );
}

#[test]
fn same_spelling_in_sibling_functions_has_independent_proof() {
    use EmbeddedSqlKind::{Dynamic, Inline};
    assert_sites(
        "review-sibling-scopes.ts",
        &scoped_options(),
        &[
            Site {
                line: 6,
                expression: "tx.query('SELECT id FROM sibling_escaped')",
                sql: None,
                kind: Dynamic,
            },
            Site {
                line: 10,
                expression: "tx.query('SELECT id FROM sibling_untouched')",
                sql: Some("SELECT id FROM sibling_untouched"),
                kind: Inline,
            },
        ],
    );
}
