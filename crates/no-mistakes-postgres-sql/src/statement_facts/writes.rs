/// One syntactic INSERT, UPDATE, or MERGE write, independent of any catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlWriteFact {
    pub table: String,
    pub columns: SqlWriteColumns,
    pub line: usize,
    pub column: usize,
    pub column_keys: Option<Vec<String>>,
    #[doc(hidden)]
    pub self_assignment_only: bool,
    #[doc(hidden)]
    pub default_values: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlWriteColumns {
    Named(Vec<String>),
    Positional(Option<usize>),
    All,
}
