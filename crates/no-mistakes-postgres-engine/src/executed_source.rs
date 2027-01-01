use crate::{EmbeddedSqlKind, UndeclaredExecutorTypeSummary};
use serde::Serialize;
pub mod imports;
pub mod output;
mod sql_outputs;
mod types;
pub use sql_outputs::{SqlOutput, SqlOutputCondition, SqlOutputKind};
pub use types::{ExecutedPostgresResolvedImport, ExecutedPostgresSource, ExecutedPostgresSql};

/// Executed statements plus missing-type and unresolved-receiver diagnostics.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedPostgresSqlReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sql_outputs: Option<Vec<SqlOutput>>,
    pub statements: Vec<ExecutedPostgresSql>,
    pub undeclared_executor_types: Vec<UndeclaredExecutorTypeSummary>,
    /// Configured imported types whose receiver shapes have no executor proof.
    pub unresolved_executor_receivers: Vec<UndeclaredExecutorTypeSummary>,
}
