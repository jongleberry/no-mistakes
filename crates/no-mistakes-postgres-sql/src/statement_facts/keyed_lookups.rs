/// One duplicate keyed lookup of the same relation within a single statement scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlDuplicateKeyedLookupFact {
    /// Canonical target relation name (e.g. `people` or `public.people`).
    pub relation: String,
    /// Human-readable normalized key summary (e.g. `id = n.owner_id`).
    pub key_display: String,
    /// 1-based line of the first lookup (rebased to physical source line for embedded SQL).
    pub first_line: usize,
    /// 1-based SQL column of the first lookup.
    pub first_column: usize,
    /// 1-based line of the duplicate lookup (rebased to physical source line for embedded SQL).
    pub line: usize,
    /// 1-based SQL column of the duplicate lookup.
    pub column: usize,
}

/// A relation read from a join or a scalar subquery, before catalog classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlViewUseFact {
    /// Canonical relation identity.
    pub relation: String,
    /// Whole-row embedding is the only use of the view and the lookup uses its ID.
    pub whole_row_on_id: bool,
    /// Positional aliases applied to the relation columns at this reference.
    pub column_aliases: Vec<String>,
    /// Unqualified columns whose binding needs catalog evidence.
    pub unqualified_columns: Vec<String>,
    /// Bare whole-row arguments that may resolve to a view column.
    pub row_arguments: Vec<String>,
    /// One-based source line.
    pub line: usize,
    /// One-based SQL column.
    pub column: usize,
}
