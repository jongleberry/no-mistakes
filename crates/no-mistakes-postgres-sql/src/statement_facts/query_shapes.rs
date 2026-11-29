#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlQueryShape {
    ConstantMaterializedCte,
    CountBooleanExpression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlQueryShapeFact {
    pub shape: SqlQueryShape,
    pub line: usize,
    pub column: usize,
}
