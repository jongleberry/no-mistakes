use super::{Presence, TemporaryRelations};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn quoted_candidates_follow_the_statement_path_and_rollback() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/postgres/replay-batches/quoted.sql"
    ));
    let mut session = TemporaryRelations::default();
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut saw_rename = false;
    for statement in statements {
        session.track_parents(&statement);
        session.apply(&statement, &mut [], None, None);
        if matches!(statement, sqlparser::ast::Statement::AlterTable(_)) {
            saw_rename = true;
            let presence = &session.state.pending_ddl.presence;
            assert_eq!(presence["app.\"item.v2\""], Presence::RenameCandidate);
            assert_eq!(presence["other.\"item.v2\""], Presence::Absent);
        }
    }
    assert!(saw_rename);
    assert_eq!(
        super::resolve(
            &session.state.pending_ddl.presence,
            &["app".into()],
            "\"item.v1\"".into(),
        ),
        "app.\"item.v1\""
    );
    assert_eq!(
        session.state.pending_ddl.presence["app.\"item.v2\""],
        Presence::Absent
    );
}

#[test]
fn bare_rename_shares_snapshot_and_visits_only_namesakes() {
    let sql = include_str!("../../../../../../../test-cases/postgres/replay-batches/savepoint.sql");
    let mut session = TemporaryRelations::default();
    crate::statements::work::begin();
    for statement in Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap() {
        session.track_parents(&statement);
        session.apply(&statement, &mut [], None, None);
        if matches!(statement, sqlparser::ast::Statement::AlterTable(_)) {
            assert!(std::sync::Arc::ptr_eq(
                &session.savepoints[0].1.namesakes,
                &session.state.namesakes,
            ));
        }
    }
    assert_eq!(crate::statements::work::finish().rename_candidates, 2);
    assert!(!session.state.namesakes.contains_key("later"));
}
