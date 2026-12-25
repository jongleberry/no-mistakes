//! What an alias, a type annotation or a class tells about a value.

use super::{ArgExpr, ConstructSite};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAlias {
    pub scope: usize,
    pub name: String,
    pub target: ArgExpr,
}

/// A parameter annotated with a type name, such as `db: Pool` or `db: pg.Pool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedParameter {
    pub scope: usize,
    pub name: String,
    pub type_name: String,
    /// The function writes the name, so it no longer names one pool.
    pub reassigned: bool,
}

/// One piece of evidence about an instance field. A field may have several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassField {
    pub class: u32,
    pub name: String,
    pub type_name: Option<String>,
    pub construct: Option<ConstructSite>,
    pub value: Option<ArgExpr>,
}

/// A place that may put another value in a field. It counts from `offset` to `until`,
/// the end of the method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldWrite {
    pub class: u32,
    pub name: String,
    pub offset: u32,
    pub until: u32,
}
