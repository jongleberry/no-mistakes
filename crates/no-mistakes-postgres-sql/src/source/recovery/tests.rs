use super::recover_failed;
use crate::source::{parse_postgres_source, PostgresSqlSource};
use serde_json::Value;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

fn facts(tree: &str, name: &str) -> Value {
    let path = crate::test_support::fixture_root(tree).join(name);
    serde_json::to_value(parse_postgres_source(&PostgresSqlSource {
        file_name: None,
        sql: std::fs::read_to_string(path).unwrap(),
    }))
    .unwrap()
}

/// One line per statement and diagnostic at any depth, diagnostics before
/// statements at each level.
fn outline(value: &Value, depth: usize, lines: &mut Vec<String>) {
    match value {
        Value::Array(values) => values.iter().for_each(|value| outline(value, depth, lines)),
        Value::Object(object) => {
            let indent = "  ".repeat(depth);
            let line = |span: &Value| span["start"]["line"].to_string();
            if let Some(message) = object.get("message").and_then(Value::as_str) {
                let at = line(&value["span"]);
                lines.push(format!("{indent}diagnostic {at}: {message}"));
            }
            if object.contains_key("ordinal") && object.contains_key("sql") {
                let sql = object["sql"].as_str().unwrap().lines().next().unwrap();
                let at = line(&value["span"]);
                lines.push(format!("{indent}statement {at}: {sql}"));
            }
            // Key order differs between builds, as serde_json features unify.
            let mut entries: Vec<_> = object.iter().collect();
            entries.sort_by_key(|(key, _)| *key);
            for (key, value) in entries {
                let nested = matches!(key.as_str(), "statements" | "block" | "wrapper");
                outline(value, depth + usize::from(nested), lines);
            }
        }
        _ => {}
    }
}

#[test]
fn every_statement_after_a_failed_one_is_a_fact_or_a_diagnostic() {
    let mut lines = Vec::new();
    for name in [
        "plain",
        "two-bad",
        "bad-at-end",
        "quoted-delimiters",
        "splice-markers",
        "psql-lines",
        "copy",
        "copy-atomic-procedure",
        "begin-atomic",
        "dollar-body",
        "do-blocks",
        "do-case",
        "top-level-blocks",
        "routine-blocks",
        "unclosed-blocks",
        "statement-heads",
        "more-heads",
        "unconsumed",
        "kept-ends",
        "view-begin-column",
        "index-begin-column",
        "nested-case-expression",
        "closed-case",
        "unclosed-routine",
        "unclosed-case",
        "names-and-strays",
        "clean",
        "atomic-procedures",
        "atomic-procedures-failing",
        "do-nested-blocks",
        "do-nested-blocks-failing",
        "do-nested-handlers",
        "do-nested-handlers-failing",
        "do-branch-blocks",
        "do-nested-mixed",
        "atomic-procedure-unclosed",
        "stray-end",
    ] {
        lines.push(format!("== {name}"));
        let facts = facts("postgres-recovery", &format!("{name}.sql"));
        outline(&facts, 0, &mut lines);
    }
    insta::assert_snapshot!("recovery", lines.join("\n"));
}

#[test]
fn a_statement_rejected_past_the_new_forms_keeps_the_next_one() {
    let facts = facts("postgres-unreserved-forms", "recovery.sql");
    assert_eq!(facts["diagnostics"].as_array().unwrap().len(), 6);
    assert_eq!(facts["statements"].as_array().unwrap().len(), 6);
}

#[test]
fn function_bodies_and_wrappers_keep_the_next_statement_too() {
    let facts = facts("postgres-unreserved-forms", "nested-recovery.sql");
    let statements = facts["statements"].as_array().unwrap();
    assert_eq!(statements.len(), 6);
    for function in &statements[..2] {
        let children = &function["function"]["wrapper"]["statements"];
        assert_eq!(children.as_array().unwrap().len(), 1, "{function}");
        assert_eq!(children[0]["sql"], "SELECT 1;");
    }
}

#[test]
fn only_a_delimiter_read_last_stops_recovery() {
    let next = |consumed: usize| {
        let mut parser = Parser::new(&PostgreSqlDialect {})
            .try_with_sql("a; b c; d")
            .unwrap();
        for _ in 0..consumed {
            parser.next_token();
        }
        recover_failed(&mut parser, 0, &[]);
        parser.next_token();
        parser.peek_token().token.to_string()
    };
    // Stopped after `a`, on the consumed `;`, and past it.
    assert_eq!(next(1), "b");
    assert_eq!(next(2), "b");
    assert_eq!(next(3), "d");
}
