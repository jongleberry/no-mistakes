use super::ExecutedPostgresSql;
use crate::{embedded::walk::outputs::Facts, TrustedSqlTag};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SqlOutputKind {
    Returned,
    Exported,
    Pushed,
    Executed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlOutput {
    pub file_name: String,
    pub kind: SqlOutputKind,
    /// Half-open UTF-8 byte offsets of the output expression or executor call.
    pub start: u32,
    pub end: u32,
    pub sql_text: Option<String>,
    pub complete: bool,
    pub incomplete_reason: Option<String>,
    pub helpers: Vec<TrustedSqlTag>,
}

impl Facts {
    pub fn execution(&mut self, span: (u32, u32), statements: &[ExecutedPostgresSql]) {
        let helpers = self.executions.remove(&span).unwrap_or_default();
        for statement in statements {
            self.outputs.push(SqlOutput {
                file_name: statement.file_name.clone(),
                kind: SqlOutputKind::Executed,
                start: span.0,
                end: span.1,
                sql_text: statement.sql_text.clone(),
                complete: statement.complete,
                incomplete_reason: statement.incomplete_reason.clone(),
                helpers: helpers.clone(),
            });
        }
    }

    pub fn finish(mut self, file_name: &str) -> Vec<SqlOutput> {
        for output in &mut self.outputs {
            file_name.clone_into(&mut output.file_name);
        }
        self.outputs.sort_by_key(|o| (o.start, o.end));
        self.outputs
    }
}
