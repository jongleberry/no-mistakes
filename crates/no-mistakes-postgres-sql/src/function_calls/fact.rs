use super::SqlFunctionClause;

/// One function expression, excluding column and alias identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqlFunctionCallFact {
    pub name_parts: Vec<String>,
    pub line: usize,
    pub column: usize,
    /// None for calls outside the supported clauses, including FROM and GROUP BY.
    pub clause: Option<SqlFunctionClause>,
    #[doc(hidden)]
    pub in_cte: bool,
}

impl SqlFunctionCallFact {
    /// Construct a call fact outside a CTE.
    pub fn new(
        name_parts: Vec<String>,
        line: usize,
        column: usize,
        clause: Option<SqlFunctionClause>,
    ) -> Self {
        Self {
            name_parts,
            line,
            column,
            clause,
            in_cte: false,
        }
    }
}
