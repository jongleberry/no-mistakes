//! Parameter shape retained from a helper declaration.

use super::{Expr, ScalarType};

#[derive(Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    /// `SQLStatement`-typed or in a union with it: may receive a builder.
    pub builder: bool,
    /// Annotated as a primitive value, so it cannot be or hold a builder.
    pub scalar: bool,
    /// The one primitive type its scalar portion names, when there is one.
    pub scalar_type: Option<ScalarType>,
    /// Array-of-primitives annotated: binds as one value, stays a container.
    pub array: bool,
    pub default: Option<Expr>,
    /// The names an object pattern binds; `name` is then empty.
    pub fields: Option<Vec<Field>>,
}

/// One `key: name = default` of a destructured parameter.
#[derive(Clone, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub name: String,
    /// May hold SQL (including in a union or SQL-building default).
    pub builder: bool,
    /// Like [`Param::scalar`].
    pub scalar: bool,
    /// Like [`Param::scalar_type`].
    pub scalar_type: Option<ScalarType>,
    /// Like [`Param::array`].
    pub array: bool,
    pub default: Option<Expr>,
}
