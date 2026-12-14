/// Schema-qualified changes visible at this statement, including those
/// whose transaction will ultimately roll back.
pub type PendingDdl = std::sync::Arc<std::collections::BTreeSet<(String, Option<String>)>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlQueryShape {
    ConstantMaterializedCte,
    CountBooleanExpression,
    CountColumn {
        table: String,
        pending_ddl: PendingDdl,
        column: String,
        possible_temporary: Option<SqlPossibleTemporary>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlQueryShapeFact {
    pub shape: SqlQueryShape,
    pub line: usize,
    pub column: usize,
}
use super::SqlPossibleTemporary;
