use super::apply_unanalyzable;
use crate::migration::extract_migration_facts;
use crate::types::SqlUnanalyzableStatement;
use crate::SchemaState;

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

fn state_with_indexes() -> SchemaState {
    replay(
        "CREATE TABLE public.accounts (id bigint); CREATE TABLE audit.accounts (id bigint); CREATE UNIQUE INDEX public.account_expr ON public.accounts ((id + 1)); CREATE UNIQUE INDEX audit.account_expr ON audit.accounts ((id + 1));",
    )
}

fn unsupported_alter_index(sql: &str) -> SqlUnanalyzableStatement {
    let facts = extract_migration_facts(sql);
    facts.unanalyzable_statements.first().unwrap().clone()
}

#[test]
fn unqualified_unsupported_alter_index_stays_untargeted_when_the_path_is_unknown() {
    let mut state = state_with_indexes();
    let statement =
        unsupported_alter_index("ALTER INDEX account_expr ALTER COLUMN 1 SET STATISTICS -1;");
    apply_unanalyzable(
        &mut state,
        &crate::schema_state::SchemaProvenance::new("01.sql", statement.line),
        &statement,
        true,
    );
    assert!(state
        .opaque_statements
        .iter()
        .any(|statement| statement.target.is_none()
            && statement.reason == "unanalyzable SQL statement"));
}

#[test]
fn qualified_unsupported_alter_index_keeps_the_explicit_owner_when_the_path_is_unknown() {
    let mut state = state_with_indexes();
    let statement =
        unsupported_alter_index("ALTER INDEX audit.account_expr ALTER COLUMN 1 SET STATISTICS -1;");
    apply_unanalyzable(
        &mut state,
        &crate::schema_state::SchemaProvenance::new("01.sql", statement.line),
        &statement,
        true,
    );
    assert!(state.opaque_statements.iter().any(|statement| {
        statement.target == Some(("audit".into(), "accounts".into()))
            && statement.reason == "unanalyzable SQL statement"
    }));
}

#[test]
fn replay_passes_unknown_path_state_to_unsupported_alter_index_handling() {
    let state = replay(
        "CREATE TABLE public.accounts (id bigint); CREATE TABLE audit.accounts (id bigint); CREATE UNIQUE INDEX public.account_expr ON public.accounts ((id + 1)); CREATE UNIQUE INDEX audit.account_expr ON audit.accounts ((id + 1)); SET search_path TO public; DO $$ BEGIN IF pg_is_in_recovery() THEN SET search_path TO audit; END IF; END $$; ALTER INDEX account_expr ALTER COLUMN 1 SET STATISTICS -1;",
    );
    assert!(state
        .opaque_statements
        .iter()
        .any(|statement| statement.target.is_none()
            && statement.reason == "unanalyzable SQL statement"));
}
