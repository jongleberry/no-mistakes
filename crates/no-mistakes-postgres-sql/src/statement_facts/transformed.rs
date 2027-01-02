/// Predicate context for a cast or function applied to a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlTransformedColumnClause {
    Where,
    Join,
    Having,
}

/// Evidence for an outer value fixed for each scan of a correlated query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlCorrelation {
    Column(SqlTransformedColumnProbeFact),
    DeclaredUuid,
}

/// A syntactic column reference below a cast or function, resolved against base relations.
/// An empty table needs catalog disambiguation; absent candidates mean unknown scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlTransformedColumnUseFact {
    pub table: String,
    pub column: String,
    pub candidate_tables: Option<Vec<String>>,
    pub clause: SqlTransformedColumnClause,
    pub line: usize,
    pub column_position: usize,
    pub transformation: String,
    pub expression: std::sync::Arc<sqlparser::ast::Expr>,
    pub outer_join_residual: bool,
    pub index_operand: bool,
    pub expression_single_relation: bool,
    pub expression_relations: std::sync::Arc<Vec<SqlTransformedColumnProbeFact>>,
    pub expression_site: (usize, usize),
    /// Bare keys paired with an outer column when a correlation needs catalog proof.
    pub bare_anchors: Vec<(SqlTransformedColumnProbeFact, Option<SqlCorrelation>)>,
    pub driving_probe: Option<SqlTransformedColumnProbeFact>,
    /// The comparison bound reads the specific relation occurrence being probed.
    pub driving_probe_reads_target: bool,
    /// A separate mandatory ON equality binds this probe occurrence and key.
    pub driving_probe_anchored: bool,
    /// The other wrapped operand when this fact describes a cross-relation comparison.
    pub comparison_peer: Option<Box<SqlTransformedColumnUseFact>>,
}

/// Bare probe key whose catalog type must be proven before exempting driving transforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlTransformedColumnProbeFact {
    pub table: String,
    pub column: String,
    pub candidate_tables: Option<Vec<String>>,
}
