use super::{unresolved, Resolution};
use crate::{SchemaCoverageCategory as Category, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn unresolved_skips_targeted_opaque_statements_outside_the_selected_schema() {
    let facts = extract_migration_facts(
        "CREATE SCHEMA audit; CREATE TABLE audit.accounts (id bigint); DO $$ BEGIN IF pg_is_in_recovery() THEN EXECUTE 'DROP TABLE audit.accounts'; END IF; END $$;",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let [targeted] = state.opaque_statements.as_slice() else {
        panic!("expected exactly the conditional drop opaque statement");
    };
    assert_eq!(targeted.target, Some(("audit".into(), "accounts".into())));
    assert!(unresolved(&state, Some("public"), |_, _, _| Resolution::Unresolved).is_empty());
    let audit_gaps = unresolved(&state, Some("audit"), |_, _, _| Resolution::Unresolved);
    assert!(!audit_gaps.is_empty());
    assert!(audit_gaps
        .iter()
        .all(|gap| gap.file == targeted.file && gap.line == targeted.line));
}

#[test]
fn routine_only_inventory_drops_emit_gaps_only_for_routine_consumers() {
    let facts = extract_migration_facts(
        "CREATE SCHEMA app;\nDROP ROUTINE IF EXISTS app.retired() RESTRICT;",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let gaps = unresolved(&state, Some("app"), |_, _, _| Resolution::Unresolved);
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0].routine_only);
    assert_eq!(gaps[0].line, 2);
    assert!(unresolved(&state, Some("public"), |_, _, _| Resolution::Unresolved).is_empty());
}

#[test]
fn unresolved_routine_scope_survives_complete_relation_resolution() {
    let facts = extract_migration_facts(
        "CREATE SCHEMA app;\nCREATE TABLE app.accounts (id bigint NOT NULL);\nCREATE FUNCTION app.calc() RETURNS integer LANGUAGE plpgsql AS $$\nBEGIN\n    RETURN 1;\nEND",
    );
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let gaps = unresolved(&state, Some("app"), |_, _, _| Resolution::Full);
    assert_eq!(
        gaps.len(),
        1,
        "relation resolution must not clear the routine scope"
    );
    assert!(gaps[0].routine_only);
    let gaps = unresolved(&state, Some("app"), |_, category, _| {
        if category == Category::Columns {
            Resolution::Unresolved
        } else {
            Resolution::Full
        }
    });
    assert!(gaps.iter().all(|gap| !gap.routine_only));
    assert_eq!(
        gaps.iter()
            .filter(|gap| gap.routine_applies == Some(true))
            .count(),
        1,
        "the opaque statement flags routine consumers exactly once"
    );
}
