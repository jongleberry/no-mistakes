//! Values and per-path state of one helper execution.

use super::super::ScalarType;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// A string and, when the helper itself wrote it, its physical provenance.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) value: String,
    pub(super) prov: Option<RecoveredSql>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Obj {
    pub(super) props: std::sync::Arc<Vec<(String, Val)>>,
    /// Other properties exist whose values are not known.
    pub(super) open: bool,
}

#[derive(Clone, Eq)]
pub(super) enum Val {
    Str(Text),
    Bool(bool),
    /// IEEE bits keep structural equality for path state.
    Num(u64),
    Null,
    Undef,
    /// A call-site value that may be SQL. Strict evaluation needs proof
    /// at the hole before a fragment-writing tag can bind it.
    Unknown,
    /// A value treated as scalar in both modes. This includes unresolved
    /// imports as well as values proven scalar by a type or constant.
    Scalar,
    /// One of the fixed strings `typeof` returns, without saying which.
    TypeName,
    /// A primitive of one known type whose exact value is not known.
    Typed(ScalarType),
    /// Call-site non-builder or primitive of unknown value.
    Plain,
    /// [`Self::Unknown`], except that it may be SQL, or hold it: one of these
    /// builders, or a [`Self::Free`] when there is none, that a later spread may
    /// have replaced. Its text is never read, and only a tag that binds every
    /// value may bind it. `Machine::unknown` builds one in every run whenever
    /// an input may hold SQL.
    Hidden(Vec<usize>),
    /// A name the helper does not bind, or a destructured builder field whose
    /// value is not known: it can be tested but never spliced or appended.
    Free,
    Obj(Obj),
    /// An array whose elements are all known.
    Arr(std::sync::Arc<[Val]>),
    /// An array of scalar data whose length and items are not known: the
    /// annotation proves no element can be or hold SQL, so it binds as one
    /// value, but reads of its length or items stay unknown.
    ScalarArray,
    /// A builder, by heap index.
    Sql(usize),
}

impl Val {
    /// Exhaustive, so that a new kind of value has to be placed here.
    pub(super) fn is_unknown(&self) -> bool {
        match self {
            Self::Unknown
            | Self::Scalar
            | Self::TypeName
            | Self::Typed(_)
            | Self::Plain
            | Self::Hidden(_)
            | Self::Free => true,
            Self::ScalarArray => true,
            Self::Str(_) | Self::Bool(_) | Self::Num(_) | Self::Null | Self::Undef => false,
            Self::Obj(_) | Self::Arr(_) | Self::Sql(_) => false,
        }
    }
}

pub(super) use super::path::{empty_sql, Path};
