/// Schema-qualified changes visible at this statement, including those
/// whose transaction will ultimately roll back.
type Names = std::sync::Arc<std::collections::BTreeSet<(String, Option<String>)>>;
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PendingDdl {
    pub restored_default: bool,
    pub direct: Names,
    pub recursive: Names,
    /// Statement-time presence supersedes the initial search-path inventory.
    /// A catalog-only rename establishes a name without establishing ancestry.
    pub presence: std::sync::Arc<std::collections::BTreeMap<String, SqlRelationPresence>>,
    /// Only locally established links override final catalog ancestry.
    pub parents: std::sync::Arc<std::collections::BTreeMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlRelationPresence {
    Present,
    Absent,
    Possible,
    /// A guarded rename depends on the input inventory at this source.
    IfPresent(String),
}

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
