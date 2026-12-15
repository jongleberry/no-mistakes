use crate::{EmbeddedSqlKind, UndeclaredExecutorTypeSummary};
use serde::Serialize;
pub mod imports;
pub mod output;
mod types;
pub use types::{ExecutedPostgresResolvedImport, ExecutedPostgresSource, ExecutedPostgresSql};

/// Executed statements plus missing-type and unresolved-receiver diagnostics.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedPostgresSqlReport {
    pub statements: Vec<ExecutedPostgresSql>,
    pub undeclared_executor_types: Vec<UndeclaredExecutorTypeSummary>,
    /// Configured imported types whose receiver shapes have no executor proof.
    pub unresolved_executor_receivers: Vec<UndeclaredExecutorTypeSummary>,
}
