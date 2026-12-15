use super::drop_table;
use crate::migration::extract_migration_facts;
use crate::{SchemaProvenance, SchemaState, SqlQualifiedName};

fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn drop_removes_targeted_opaque_statements_for_the_dropped_relation() {
    let mut state = replay(
        "CREATE TABLE accounts (id bigint); CREATE TRIGGER audit BEFORE INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION audit_account();",
    );
    assert!(!state.opaque_statements.is_empty());
    drop_table(
        &mut state,
        &SqlQualifiedName {
            schema: None,
            name: "accounts".into(),
        },
        false,
        false,
        &SchemaProvenance::new("01.sql", 3),
    );
    assert!(state.opaque_statements.is_empty());
}

#[test]
fn drop_remaps_routine_scope_when_removing_earlier_targeted_gaps() {
    let state = replay(
        "CREATE TABLE accounts (id bigint); CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1)); ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1; CREATE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1; DO $migration$\nBEGIN\n    IF current_setting('app.replace_routine', true) = 'on' THEN\n        EXECUTE 'CREATE OR REPLACE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1 + 2';\n    END IF;\nEND\n$migration$; DROP TABLE accounts;",
    );
    assert_eq!(
        state.opaque_statements.len(),
        1,
        "{:?}",
        state.opaque_statements
    );
    assert!(state.opaque_statements[0]
        .reason
        .contains("conditional schema statement"));
    assert_eq!(state.opaque_routine_applies(0, Some("public")), Some(true));
}

#[test]
fn rename_retargets_targeted_opaque_statements_to_the_final_relation() {
    let state = replay(
        "CREATE TABLE accounts (id bigint); CREATE TRIGGER audit BEFORE INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION audit_account(); ALTER TABLE accounts RENAME TO accounts_renamed;",
    );
    assert!(state.opaque_statements.iter().any(|statement| {
        statement.target == Some(("public".into(), "accounts_renamed".into()))
    }));
    assert!(!state
        .opaque_statements
        .iter()
        .any(|statement| { statement.target == Some(("public".into(), "accounts".into())) }));
}

#[test]
fn drop_removes_unsupported_alter_index_uncertainty_with_the_index_owner() {
    let retained = replay(
        "CREATE TABLE accounts (id bigint); CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1)); ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1;",
    );
    assert!(retained.opaque_statements.iter().any(|statement| {
        statement.target == Some(("public".into(), "accounts".into()))
            && statement.reason == "unanalyzable SQL statement"
    }));
    let state = replay(
        "CREATE TABLE accounts (id bigint); CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1)); ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1; DROP TABLE accounts; CREATE TABLE accounts (id bigint);",
    );
    assert!(!state.opaque_statements.iter().any(|statement| {
        statement.target == Some(("public".into(), "accounts".into()))
            || statement.reason == "unanalyzable SQL statement"
    }));
}

#[test]
fn cascade_drops_targeted_view_opaque_statements_with_the_dependent_view() {
    let mut state = replay(
        "CREATE TABLE accounts (id bigint); CREATE VIEW account_view AS SELECT id FROM accounts;",
    );
    state
        .opaque_statements
        .push(crate::schema_state::OpaqueSchemaStatement {
            file: "01.sql".into(),
            line: 2,
            reason: "opaque view change".into(),
            target: Some(("public".into(), "account_view".into())),
            categories: vec![crate::schema_state::SchemaCoverageCategory::Columns],
            replay_step: None,
            query_catalog_only: false,
            preserves_namespace: false,
            view_kind: None,
        });
    super::super::super::auxiliary::cascade_relation_dependents(
        &mut state,
        &[("public".into(), "accounts".into())],
        &crate::schema_state::SchemaProvenance::new("01.sql", 3),
        true,
    );
    assert!(state.relation("public", "account_view").is_none());
    assert!(!state
        .opaque_statements
        .iter()
        .any(|statement| { statement.target == Some(("public".into(), "account_view".into())) }));
}

#[test]
fn view_schema_moves_retarget_targeted_opaque_statements() {
    let state = replay(
        "CREATE VIEW account_view AS SELECT 1 AS id; DO $$ BEGIN IF pg_is_in_recovery() THEN DROP VIEW account_view; END IF; END $$; ALTER VIEW account_view SET SCHEMA audit;",
    );
    assert!(state
        .opaque_statements
        .iter()
        .any(|statement| { statement.target == Some(("audit".into(), "account_view".into())) }));
    assert!(!state
        .opaque_statements
        .iter()
        .any(|statement| { statement.target == Some(("public".into(), "account_view".into())) }));
}

#[test]
fn caught_detach_cascade_invalidates_qualified_row_type_domains_and_routines() {
    let state = replay(
        "
        CREATE TABLE public.events (id int) PARTITION BY RANGE (id);
        CREATE TABLE public.events_archive PARTITION OF public.events FOR VALUES FROM (0) TO (100);
        CREATE DOMAIN public.archive_row AS public.events_archive;
        CREATE DOMAIN public.archive_row_copy AS public.archive_row;
        CREATE FUNCTION public.read_copy(payload public.archive_row_copy) RETURNS int LANGUAGE sql AS $$ SELECT (payload).id $$;
        CREATE VIEW public.copy_report AS SELECT public.read_copy(NULL::public.archive_row_copy) AS id;
        DO $$
        BEGIN
            ALTER TABLE public.events DETACH PARTITION public.events_archive;
            IF current_setting('app.rollback_detach', true) = 'yes' THEN
                RAISE EXCEPTION 'restore';
            END IF;
        EXCEPTION
            WHEN raise_exception THEN NULL;
        END $$;
        DROP TABLE public.events CASCADE;
        ",
    );
    for domain in ["archive_row", "archive_row_copy"] {
        let key = ("public".into(), domain.into());
        assert_eq!(state.domains.get(&key), Some(&false), "{domain}");
        assert!(state.uncertain_domains.contains(&key), "{domain}");
    }
    let read_copy = state
        .functions
        .values()
        .find(|function| function.definition.contains("read_copy"))
        .expect("read_copy should stay uncertain");
    assert!(!read_copy.has_proven_identity());
    assert!(!state
        .relation("public", "copy_report")
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_presence());
}
