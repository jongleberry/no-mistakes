//! The alternatives a `const` string binding holds, for a helper argument.
use super::super::super::super::super::ScopeVisitor;
use super::super::super::super::{Recovered, ValueKind};
use super::{constant, plain};
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn const_strings_of(
        &self,
        expr: &Expression<'_>,
    ) -> Option<Vec<Recovered>> {
        let [constraints] = self.variant_paths.as_slice() else {
            return None;
        };
        let values = constant(self, expr, constraints)?;
        let strings = plain(&values) && values.iter().all(|value| value.value == ValueKind::Sql);
        strings.then_some(values)
    }
}
