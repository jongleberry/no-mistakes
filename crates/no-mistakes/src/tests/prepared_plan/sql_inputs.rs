use super::{revisions::RevisionRead, PreparedTestPlanRequest};
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::Statement;
use std::path::Path;

impl PreparedTestPlanRequest {
    // Several runners can miss the same change in one impacted-checks request.
    pub fn unaccounted_sql_input(&self, file: &str) -> Option<&'static str> {
        let path = crate::config::resolve(&self.root, Path::new(file));
        *self.sql_inputs.entry(path.clone()).or_insert_with(|| {
            let source = match self.revisions.read_after_state(&path) {
                RevisionRead::Present(source) => Some(source),
                RevisionRead::Absent => self.revisions.read_base(&path),
                RevisionRead::MissingRef | RevisionRead::Failed => None,
            };
            let Some(source) = source else {
                return Some("SQL file with unavailable contents");
            };
            let Ok(statements) = parse_postgres_sql(&source) else {
                return Some("SQL file with a parse error");
            };
            statements
                .iter()
                .any(defines_object)
                .then_some("SQL object definition")
        })
    }
}

fn defines_object(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::CreateView(_)
            | Statement::CreateFunction(_)
            | Statement::CreateTrigger(_)
            | Statement::CreateType { .. }
            | Statement::CreateTable(_)
    )
}
