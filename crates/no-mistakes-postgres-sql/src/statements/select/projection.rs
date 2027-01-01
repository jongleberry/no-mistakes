use super::super::predicates::Projection;

use sqlparser::ast::{Expr, Select};

pub struct Policy<'a, P> {
    pub(super) positions: super::super::value::PlaceholderPositions<'a>,
    pub(super) projection: &'a P,
    pub(super) ranked: &'a [(&'a Select, &'a Expr)],
    pub(super) narrowed: bool,
}

impl<P> Copy for Policy<'_, P> {}
impl<P> Clone for Policy<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn policy<'a, P: Projection>(
    positions: super::super::value::PlaceholderPositions<'a>,
    projection: &'a P,
) -> Policy<'a, P> {
    Policy {
        positions,
        projection,
        ranked: &[],
        narrowed: false,
    }
}

impl<P> Policy<'_, P> {
    pub(super) fn with_narrowed(self, narrowed: bool) -> Self {
        Self { narrowed, ..self }
    }
}
