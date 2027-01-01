use super::ExecutedPostgresSql;
use crate::{embedded::walk::outputs::Facts, TrustedSqlTag};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SqlOutputKind {
    Returned,
    Exported,
    Pushed,
    Appended,
    Executed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlOutputCondition {
    pub parameter: String,
    pub declaration_start: u32,
    pub value: bool,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<SqlOutputCondition>,
}

impl Facts {
    pub fn execution(&mut self, span: (u32, u32), statements: &[ExecutedPostgresSql]) {
        // Rejected forwarding slots and synthetic calls have no proven SQL input.
        // Missing evidence cannot certify an empty contributor set.
        let proof = self.executions.get(&span);
        let unresolved = proof.is_none_or(|p| p.unresolved);
        let alternatives = proof
            .and_then(|p| p.alternatives.as_deref())
            .filter(|pair| {
                // Imported projections may replace the lexical variants. Both texts
                // must still be present, independent of the final output order.
                statements.len() == 2
                    && pair
                        .by_text
                        .iter()
                        .all(|(sql, _)| statements.iter().any(|s| s.sql_text.as_ref() == Some(sql)))
            });
        for statement in statements {
            self.outputs.push(SqlOutput {
                file_name: statement.file_name.clone(),
                kind: SqlOutputKind::Executed,
                start: span.0,
                end: span.1,
                sql_text: statement
                    .sql_text
                    .clone()
                    .map(|text| crate::embedded::publish_placeholders_with_positions(text).0),
                complete: statement.complete && !unresolved,
                incomplete_reason: statement
                    .incomplete_reason
                    .clone()
                    .or_else(|| unresolved.then(|| "unresolved-sql-fragment".into())),
                condition: alternatives.and_then(|pair| {
                    pair.by_text
                        .iter()
                        .find(|(sql, _)| statement.sql_text.as_ref() == Some(sql))
                        .map(|(_, condition)| condition.clone())
                }),
                helpers: proof.map(|p| p.helpers.clone()).unwrap_or_default(),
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
