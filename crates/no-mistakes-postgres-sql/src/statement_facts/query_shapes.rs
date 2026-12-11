#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlQueryShape {
    ConstantMaterializedCte,
    CountBooleanExpression,
    CountColumn { table: String, column: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlQueryShapeFact {
    pub shape: SqlQueryShape,
    pub line: usize,
    pub column: usize,
}
