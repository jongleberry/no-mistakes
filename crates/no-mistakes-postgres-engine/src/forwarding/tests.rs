use super::{collect, ForwardedKind};
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;

fn summaries(source: &str) -> super::ForwardedFunctions {
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(
        Path::new("forwarding.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(
        parsed.diagnostics.is_empty(),
        "fixture must parse: {:?}",
        parsed.diagnostics
    );
    collect(&parsed.program)
}

#[test]
fn positional_forwarding_records_executor_and_sql_slots() {
    let found =
        summaries("function forward(tx, statement, values) { return tx(statement, values); }");
    let summary = found.functions.get("forward").expect("forwarding summary");
    assert!(matches!(
        summary.kind,
        ForwardedKind::ExecutorParameter {
            executor: 0,
            sql: 1,
            parameters: 3
        }
    ));
    assert!(found.inner_calls.contains_key(&summary.inner));
    assert!(found.written.is_empty() && found.external.is_empty());
}

#[test]
fn executor_need_not_be_the_first_parameter() {
    let found = summaries("function forward(statement, tx) { return tx(statement); }");
    let summary = found.functions.get("forward").expect("forwarding summary");
    assert!(matches!(
        summary.kind,
        ForwardedKind::ExecutorParameter {
            executor: 1,
            sql: 0,
            parameters: 2
        }
    ));
}

#[test]
fn non_exact_positional_bodies_are_rejected() {
    for (name, body) in [
        ("transformed", "return tx(statement.trim());"),
        ("reordered", "return tx(values, statement);"),
        ("spread", "return tx(...values);"),
        ("extraEffect", "sideEffect(); return tx(statement);"),
        ("extraArgument", "return tx(statement, values, null);"),
    ] {
        let source = format!("function {name}(tx, statement, values) {{ {body} }}");
        assert!(
            !summaries(&source).functions.contains_key(name),
            "{name} must not be exact forwarding"
        );
    }
    for source in [
        "function shadowed(tx, statement) { return tx(tx, statement); }",
        "function defaulted(tx = read, statement) { return tx(statement); }",
        "function destructured({ tx }, statement) { return tx(statement); }",
        "function rest(tx, ...statement) { return tx(statement); }",
    ] {
        assert!(summaries(source).functions.is_empty(), "{source}");
    }
}

#[test]
fn reflect_forwarding_requires_exact_reflect_apply_shape() {
    let found = summaries(
        "function reflectForward(...args) { return Reflect.apply(client.query, client, args); }",
    );
    assert!(matches!(
        found.functions.get("reflectForward").map(|summary| &summary.kind),
        Some(ForwardedKind::Reflect { root, method }) if root == "client" && method == "query"
    ));
    for source in [
        "function reflectForward(...args) { return Reflect.apply(client.query, other, args); }",
        "function reflectForward(...args) { return Reflect.apply(client.query, client, arguments); }",
        "function reflectForward(...args) { return Reflect.apply(client.query, client, args, null); }",
        "function reflectForward(args) { return Reflect.apply(client.query, client, args); }",
    ] {
        assert!(summaries(source).functions.is_empty(), "{source}");
    }
}

#[test]
fn writes_and_eval_make_forwarding_unstable() {
    for (source, name) in [
        (
            "function forward(tx, sql) { return tx(sql); } forward = null;",
            "forward",
        ),
        (
            "function forward(tx, sql) { return tx(sql); } forward++;",
            "forward",
        ),
        (
            "function forward(tx, sql) { return tx(sql); } delete forward;",
            "forward",
        ),
        (
            "function forward(tx, sql) { return tx(sql); } eval('');",
            "forward",
        ),
        (
            "function forward(tx, sql) { return tx(sql); } ({ forward } = object);",
            "forward",
        ),
    ] {
        let found = summaries(source);
        assert!(found.written.contains(name), "{source}");
    }
}

#[test]
fn exports_are_external_and_duplicate_declarations_are_rejected() {
    let direct = summaries("export function forward(tx, sql) { return tx(sql); }");
    assert!(direct.external.contains("forward"));
    let named = summaries(
        "function forward(tx, sql) { return tx(sql); } export { forward as runForward };",
    );
    assert!(named.external.contains("forward"));
    let duplicate = summaries(
        "function forward(tx, sql) { return tx(sql); } function forward(tx, sql) { return tx(sql); }",
    );
    assert!(!duplicate.functions.contains_key("forward"));
}
