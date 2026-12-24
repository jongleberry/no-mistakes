/// One executed `INSERT` recovered from PostgreSQL SQL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlInsertFact {
    pub table: String,
    /// Qualified identifier with PostgreSQL case and quoting preserved.
    pub catalog_table: String,
    pub line: usize,
    pub column: usize,
    pub executed: bool,
    pub on_conflict: Option<SqlOnConflictFact>,
    pub guarded_select: bool,
    pub target_columns: Vec<String>,
    /// Whole columns assigned from their same-named EXCLUDED values.
    pub overwritten_columns: Vec<String>,
    /// INSERT `SET` assignments, or column/value forms from `VALUES` / `SELECT`.
    pub assignments: Vec<SqlAssignmentFact>,
}

/// `ON CONFLICT` action recovered from an INSERT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlOnConflictFact {
    pub action: SqlOnConflictAction,
    pub arbiter: SqlConflictArbiter,
    pub assignments: Vec<SqlAssignmentFact>,
    pub where_proof: SqlConflictWhereProof,
    #[doc(hidden)]
    pub copies_conflict_keys_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlOnConflictAction {
    DoNothing,
    DoUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlConflictArbiter {
    Columns(Vec<String>),
    /// Source expression dependencies; `unknown` means membership cannot be proven.
    Expressions {
        columns: Vec<String>,
        /// Columns listed on their own, so equal in the conflicting row.
        plain: Vec<String>,
        /// Columns that participate in one expression and must move together.
        groups: Vec<Vec<String>>,
        unknown: bool,
    },
    Constraint(String),
    Unknown,
}

/// One SET/VALUES assignment classified without keeping the sqlparser AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlAssignmentFact {
    pub column: String,
    pub form: SqlValueForm,
    /// What the subscripts and slice bounds of a target that writes part of the
    /// column read that may differ on a replay; `None` when it writes the whole
    /// column.
    pub part: Option<Vec<SqlSubscriptRead>>,
    /// The first volatile call anywhere in an `ON CONFLICT` value, outside
    /// subqueries and `COALESCE` arguments that follow the column itself.
    pub volatile: Option<String>,
}

/// Something in a target subscript that is neither a constant nor `EXCLUDED`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSubscriptRead {
    /// A column of the target row; `assigned` when the same `DO UPDATE` sets it.
    Target {
        column: String,
        assigned: bool,
    },
    Volatile {
        name: String,
    },
    /// A bind parameter or interpolated value.
    Bind,
    /// Anything else, by its SQL text; `None` for a target that cannot be read.
    Unproven {
        text: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlValueForm {
    Literal,
    Null,
    Excluded {
        column: String,
    },
    SelfRef {
        column: String,
    },
    Coalesce {
        args: Vec<SqlValueForm>,
    },
    Greatest {
        args: Vec<SqlValueForm>,
    },
    Least {
        args: Vec<SqlValueForm>,
    },
    Placeholder,
    Volatile {
        name: String,
    },
    Subquery,
    /// Only constants and `EXCLUDED` columns, through operations that repeat their result.
    Computed,
    Other,
}

/// Conjunctive no-op proofs on `ON CONFLICT … WHERE`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlConflictWhereProof {
    pub distinct_from_excluded: Vec<String>,
    pub null_and_excluded_not_null: Vec<String>,
    pub disjunctive: bool,
}
