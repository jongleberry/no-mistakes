use super::known_signature;
use crate::migration::extract_migration_facts;
use crate::parse::parse_postgres_expression;
use crate::schema_state::SchemaState;
use sqlparser::ast::{Expr, FunctionArguments};
use std::collections::BTreeMap;

#[test]
fn known_signature_covers_cast_typed_string_placeholders_numbers_and_rejects_unknown() {
    let mut columns = BTreeMap::from([
        ("col".into(), "uuid".into()),
        ("$1".into(), "citext".into()),
    ]);

    let call = |sql: &str| match parse_postgres_expression(sql).unwrap() {
        Expr::Function(func) => func,
        other => panic!("expected call, got {other:?}"),
    };

    let sig = known_signature(
        &call("fn(col, text 'hi', $1, true, 42, 9223372036854775800, 1::bigint)"),
        &columns,
    )
    .unwrap();
    assert_eq!(
        sig,
        ["uuid", "text", "citext", "boolean", "integer", "bigint", "bigint"]
    );

    assert!(known_signature(&call("fn(a + b)"), &columns).is_none());
    assert!(known_signature(&call("fn(a => 1)"), &columns).is_none());
    assert!(known_signature(&call("fn(922337203685477580000)"), &columns).is_none());

    let mut no_args = call("fn()");
    no_args.args = FunctionArguments::None;
    assert!(known_signature(&no_args, &columns).is_none());
    columns.clear();
}

#[test]
fn schema_function_has_proven_definition_checks_identity_and_staleness() {
    let facts = extract_migration_facts(
        "CREATE FUNCTION public.ok() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;",
    );
    let mut state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let key = state.functions.keys().next().unwrap().clone();
    assert!(state.functions[&key].has_proven_definition());
    state.functions.get_mut(&key).unwrap().definition_stale = true;
    assert!(!state.functions[&key].has_proven_definition());
    state.functions.get_mut(&key).unwrap().definition_stale = false;
    state.functions.get_mut(&key).unwrap().identity_uncertain = true;
    assert!(!state.functions[&key].has_proven_definition());
}
