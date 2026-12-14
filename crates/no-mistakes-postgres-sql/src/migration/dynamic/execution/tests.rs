use super::Scope;
use sqlparser::tokenizer::Token;

fn fixture(file: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/table-event-forms")
            .join(file),
    )
    .unwrap()
}

#[test]
fn immediate_do_returns_keep_unreachable_ddl_out_of_live_history() {
    let facts = crate::migration::extract_migration_facts(&fixture("return-termination.sql"));
    let events: Vec<_> = facts
        .table_events
        .iter()
        .map(|event| match event {
            crate::SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                ..
            } => {
                format!("move:{relation_key}:{schema}")
            }
            crate::SqlTableSchemaEvent::Create { table, .. } => {
                format!("create:{table}")
            }
            crate::SqlTableSchemaEvent::AddColumn { column, .. } => {
                format!("add:{}", column.name)
            }
            crate::SqlTableSchemaEvent::DropColumn { columns, .. } => {
                format!("drop_col:{}", columns.join(","))
            }
            crate::SqlTableSchemaEvent::Drop { table, .. } => {
                format!("drop:{table}")
            }
        })
        .collect();
    assert_eq!(
        events,
        [
            "create:orders",
            "create:quoted_return_kept",
            "add:after_return"
        ]
    );
    // Source-based policy facts still describe unreachable SQL in the block.
    assert!(facts
        .dropped_tables
        .iter()
        .any(|drop| drop.name == "orders"));
    for table in [
        "unreachable_after_return",
        "unreachable_after_nested_return",
        "uncertain_after_conditional_return",
    ] {
        assert!(facts.tables.iter().any(|fact| fact.table_name == table));
    }
}

#[test]
fn only_definite_plain_return_stops_later_statements() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/table-event-forms/return-modes.sql");
    let source = std::fs::read_to_string(path).unwrap();
    let outer = super::super::tokenize(&source);
    let body = outer
        .iter()
        .find_map(|token| match &token.token {
            Token::DollarQuotedString(body) => Some(body.value.as_str()),
            _ => None,
        })
        .unwrap();
    let tokens = super::super::tokenize(body);
    let mut scope = Scope::default();
    let executed = super::super::statements(&tokens)
        .into_iter()
        .map(super::super::significant)
        .filter(|statement| !statement.is_empty())
        .map(|statement| scope.advance(&statement))
        .collect::<Vec<_>>();
    assert_eq!(
        executed,
        [true, true, true, true, true, true, true, false, false, false, false, false, false,]
    );
}

#[test]
fn conditional_return_makes_remaining_arm_unreachable_only_until_sibling_or_end() {
    let source = fixture("return-arm.sql");
    let outer = super::super::tokenize(&source);
    let body = outer
        .iter()
        .find_map(|token| match &token.token {
            Token::DollarQuotedString(body) => Some(body.value.as_str()),
            _ => None,
        })
        .unwrap();
    let tokens = super::super::tokenize(body);
    let mut scope = Scope::default();
    let states: Vec<u8> = super::super::statements(&tokens)
        .into_iter()
        .map(super::super::significant)
        .filter(|statement| !statement.is_empty())
        .map(|statement| match scope.advance_state(&statement) {
            super::ExecutionState::Definite => 0,
            super::ExecutionState::Conditional => 1,
            super::ExecutionState::Unreachable => 2,
        })
        .collect();
    // BEGIN+IF..RETURN(1), dead ALTER(2), ELSE..live ALTER(1), END IF(1), after_if ALTER(1), END(1)
    assert_eq!(states, [1, 2, 1, 1, 1, 1]);
}

#[test]
fn entering_exception_handler_clears_return_at_same_block_depth() {
    let sql = "DO $$ BEGIN IF true THEN BEGIN PERFORM 1/0; RETURN; ALTER TABLE public.t ADD COLUMN dead int; EXCEPTION WHEN division_by_zero THEN ALTER TABLE public.t ADD COLUMN h int; END; END IF; END $$;";
    let outer = super::super::tokenize(sql);
    let body = outer
        .iter()
        .find_map(|token| match &token.token {
            Token::DollarQuotedString(body) => Some(body.value.as_str()),
            _ => None,
        })
        .unwrap();
    let tokens = super::super::tokenize(body);
    let mut scope = Scope::default();
    let states: Vec<u8> = super::super::statements(&tokens)
        .into_iter()
        .map(super::super::significant)
        .filter(|statement| !statement.is_empty())
        .map(|statement| match scope.advance_state(&statement) {
            super::ExecutionState::Definite => 0,
            super::ExecutionState::Conditional => 1,
            super::ExecutionState::Unreachable => 2,
        })
        .collect();
    // BEGIN+IF+BEGIN+PERFORM(1), RETURN(1), dead ALTER(2), EXCEPTION..ALTER h(1), END(1), END IF(1), END(1)
    assert_eq!(states, [1, 1, 2, 1, 1, 1, 1]);
}

#[test]
fn rolled_back_create_server_does_not_bind_a_reused_name_to_the_old_wrapper() {
    use crate::schema_state::{SchemaState, SqlSchemaEventKind, SqlSchemaForeignServerChange};

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/do-server-create-rollback.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    assert!(facts.schema_events.iter().any(|event| matches!(
        &event.kind,
        SqlSchemaEventKind::ForeignServer {
            change: SqlSchemaForeignServerChange::Create { name, wrapper, .. },
            conditional: true,
        } if name == "recycled" && wrapper == "stale_fdw"
    )));
    let state = SchemaState::from_named_files(&[("do-server-create-rollback.sql", &facts)]);
    assert!(state.relation("public", "recycled_archive").is_some());
}
