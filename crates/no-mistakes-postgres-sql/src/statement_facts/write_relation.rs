use super::SqlRelationPredicateFact;

/// What one `UPDATE` or `DELETE` says about one of its relation instances.
#[doc(hidden)]
#[derive(Clone, PartialEq, Eq)]
pub struct SqlWriteRelationFact {
    /// WHERE and JOIN ON text of the statement.
    pub predicate_sql: std::sync::Arc<str>,
    /// Columns the statement puts a condition on for this instance, and
    /// whether each was qualified with it.
    pub conditioned_columns: Vec<(String, bool)>,
    /// `WITH` reads whose column the write target is joined on.
    pub claims: Vec<SqlWriteClaim>,
}

/// The read of one `WITH` item that supplies the rows of a write.
#[doc(hidden)]
#[derive(Clone, PartialEq, Eq)]
pub struct SqlWriteClaim {
    /// The base table the joined column comes from.
    pub table: String,
    pub relations: Vec<SqlRelationPredicateFact>,
    pub predicate_sql: String,
}
