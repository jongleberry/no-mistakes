//! What a type annotation or a class tells about a value.

use super::{ArgExpr, ConstructSite};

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

/// A method that assigns a field outside the constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldWrite {
    pub owner: u32,
    pub class: u32,
    pub name: String,
    pub offset: u32,
}
