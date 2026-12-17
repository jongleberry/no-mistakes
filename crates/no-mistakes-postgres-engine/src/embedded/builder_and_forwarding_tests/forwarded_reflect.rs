use super::forwarded_wrappers::source_calls;
use super::EmbeddedSqlOptions;

#[test]
fn non_database_reflect_proxy_adds_no_obligation() {
    let facts = source_calls(
        r#"import * as math from "math";
function sum(...args) { return Reflect.apply(math.sum, math, args); }
sum(1, 2);
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert!(facts.calls.is_empty(), "{facts:#?}");
}

#[test]
fn unselected_reflect_method_adds_no_obligation() {
    let facts = source_calls(
        r#"import * as client from "db";
declare namespace client { function compute(...args: unknown[]): unknown; }
function proxy(...args) { return Reflect.apply(client.compute, client, args); }
proxy("SELECT 1");
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert!(facts.calls.is_empty(), "{facts:#?}");
}

#[test]
fn reflect_forwarding_recovers_sql_only_for_selected_methods() {
    let source = r#"import * as client from "db";
function proxy(...args) { return Reflect.apply(client.read, client, args); }
proxy("SELECT 1");
"#;
    let selected = source_calls(source, &EmbeddedSqlOptions::configured("db", &[]));
    assert_eq!(selected.calls.len(), 1, "{selected:#?}");
    assert_eq!(selected.calls[0].callee, "client.read");
    assert_eq!(selected.calls[0].sql_text.as_deref(), Some("SELECT 1"));
    // An excluded method is not a recognized executor, so neither the direct
    // call nor the proxy's inner application produces an obligation.
    let excluded = source_calls(
        source,
        &EmbeddedSqlOptions::configured("db", &[]).with_exclude_executor_names(&["read".into()]),
    );
    assert!(excluded.calls.is_empty(), "{excluded:#?}");
}

#[test]
fn forwarded_calls_keep_bind_identities() {
    let facts = source_calls(
        r#"import { write } from "db";
function forward(tx, q, values) { return tx(q, values); }
forward(write, "INSERT INTO items (id) VALUES ($1)", [42]);
write("INSERT INTO items (id) VALUES ($1)", [42]);
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert_eq!(facts.calls.len(), 2, "{facts:#?}");
    assert_eq!(
        facts.calls[0].bound_parameters, facts.calls[1].bound_parameters,
        "forwarded and direct calls must carry the same bind identities: {facts:#?}"
    );
    assert_eq!(
        facts.calls[0].bound_parameters,
        vec![Some("literal:42".to_string())],
        "{facts:#?}"
    );
}

#[test]
fn forwarded_binds_follow_the_parameter_order() {
    let facts = source_calls(
        r#"import { write } from "db";
function forward(q, tx, values) { return tx(q, values); }
forward("INSERT INTO items (id) VALUES ($1)", write, [42]);
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert_eq!(facts.calls.len(), 1, "{facts:#?}");
    assert_eq!(
        facts.calls[0].bound_parameters,
        vec![Some("literal:42".to_string())],
        "{facts:#?}"
    );
}

#[test]
fn aliased_reflect_receiver_keeps_an_unresolved_obligation() {
    let facts = source_calls(
        r#"import * as db from "db";
const client = db;
function proxy(...args) { return Reflect.apply(client.read, client, args); }
proxy("SELECT 1");
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    assert_eq!(facts.calls.len(), 1, "{facts:#?}");
    assert!(facts.calls[0].is_unanalyzable(), "{facts:#?}");
    assert_eq!(facts.calls[0].sql_text, None, "{facts:#?}");
}

#[test]
fn forwarded_calls_record_the_executor_identity() {
    let facts = source_calls(
        r#"import { read, write } from "db";
function forward(tx, q, values) { return tx(q, values); }
forward(read, "SELECT 1", []);
forward(write, "SELECT 2", []);
forward(read, "SELECT 3", []);
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let callees: Vec<_> = facts
        .calls
        .iter()
        .map(|call| call.callee.as_str())
        .collect();
    assert_eq!(callees, ["read", "write", "read"], "{facts:#?}");
}
