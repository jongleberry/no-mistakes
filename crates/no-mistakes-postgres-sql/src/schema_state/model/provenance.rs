use serde::{Deserialize, Serialize};

/// Source file and 1-based line where a schema object or poisoning statement originated.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SchemaProvenance {
    #[serde(skip)]
    pub varchar_binding: Option<Box<VarcharBinding>>,
    pub file: String,
    pub line: usize,
    #[serde(skip)]
    pub(crate) replay_step: Option<usize>,
    #[serde(skip)]
    pub(crate) preserves_namespace: bool,
}

impl SchemaProvenance {
    pub fn new(file: impl Into<String>, line: usize) -> Self {
        Self {
            varchar_binding: None,
            file: file.into(),
            line: line.max(1),
            replay_step: None,
            preserves_namespace: false,
        }
    }
}

/// Exact comparison signature and its position relative to CREATE OPERATOR.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VarcharBinding {
    pub owner: String,
    pub symbol: String,
    pub before_create: bool,
    pub requires_integer_cast_check: bool,
    pub stable_casts: bool,
    pub later_overloads: Vec<ComparisonOverload>,
}

/// Catalog identity of a binary comparison overload.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub struct ComparisonOverload {
    pub owner: String,
    pub symbol: String,
    pub left: ComparisonOperand,
    pub right: ComparisonOperand,
}

/// PostgreSQL namespace and internal type name of an operator operand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub struct ComparisonOperand {
    pub schema: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadDeclaration {
    pub(crate) order: Vec<usize>,
    pub(crate) signature: ComparisonOverload,
    pub(crate) needs_catalog_first: bool,
}
