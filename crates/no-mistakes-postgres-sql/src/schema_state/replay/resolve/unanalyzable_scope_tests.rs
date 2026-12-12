use super::apply_unanalyzable;
use crate::migration::extract_migration_facts;
use crate::types::SqlUnanalyzableStatement;
use crate::SchemaState;

fn state_with_routine() -> SchemaState {
    let facts = extract_migration_facts(
        "CREATE TABLE accounts (id bigint); CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1)); CREATE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1;",
    );
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

fn unsupported(sql: &str) -> SqlUnanalyzableStatement {
    let facts = extract_migration_facts(sql);
    facts.unanalyzable_statements.first().unwrap().clone()
}

fn apply(drop_sql: &str) -> SchemaState {
    let mut state = state_with_routine();
    let statement = unsupported(drop_sql);
    apply_unanalyzable(
        &mut state,
        &crate::schema_state::SchemaProvenance::new("01.sql", statement.line),
        &statement,
        false,
    );
    state
}

fn scope_index(state: &SchemaState) -> usize {
    assert_eq!(state.opaque_statements.len(), 1);
    0
}

#[test]
fn drop_owned_records_an_unresolved_routine_scope() {
    let state = apply("DROP OWNED BY CURRENT_USER CASCADE;");
    let index = scope_index(&state);
    assert_eq!(
        state.opaque_routine_applies(index, Some("public")),
        Some(true)
    );
}

#[test]
fn cascade_drop_routine_records_an_unresolved_routine_scope() {
    let state = apply("DROP ROUTINE public.routine_one CASCADE;");
    let index = scope_index(&state);
    assert_eq!(
        state.opaque_routine_applies(index, Some("public")),
        Some(true)
    );
}

#[test]
fn unsupported_index_ddl_stays_without_routine_scope() {
    let state = apply("ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1;");
    scope_index(&state);
    for index in 0..state.opaque_statements.len() {
        assert_eq!(state.opaque_routine_applies(index, Some("public")), None);
    }
}

fn apply_failed_parse(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn failed_routine_declaration_records_a_conservative_routine_scope() {
    let state = apply_failed_parse(
        "CREATE FUNCTION app.calc() RETURNS integer LANGUAGE plpgsql AS $$\nBEGIN\n    RETURN 1;\nEND\n",
    );
    assert_eq!(state.opaque_statements.len(), 1);
    for schema in [Some("app"), Some("unrelated"), None] {
        assert_eq!(state.opaque_routine_applies(0, schema), Some(true));
    }
}

#[test]
fn failed_or_replace_procedure_declaration_records_a_routine_scope() {
    let state = apply_failed_parse(
        "CREATE OR REPLACE PROCEDURE app.calc() LANGUAGE plpgsql AS $$\nBEGIN\n    RETURN;\nEND\n",
    );
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(state.opaque_routine_applies(0, Some("app")), Some(true));
}

#[test]
fn failed_non_routine_statement_stays_without_routine_scope() {
    let state = apply_failed_parse(
        "CREATE TABLE app.accounts (id bigint);\nALTER TABLE app.accounts ADD CONSTRAINT broken CHECK (id >\n",
    );
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(state.opaque_routine_applies(0, Some("app")), None);
}
