//! Whether a binding is, or may be, a SQL builder.

use super::super::super::ScopeVisitor;
use crate::embedded::EmbeddedSqlKind;

pub(in crate::embedded::walk) fn is_builder(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    visitor.lookup(name).is_some_and(|binding| {
        // A builder with finite alternatives still has a known value.
        binding.sql_builder
            && (binding.sql.is_some() && binding.kind != EmbeddedSqlKind::Dynamic
                || binding.variants.is_some())
    })
}

/// A parameter or binding whose value may be a SQL builder, even when no text
/// is known for it here.
pub(in crate::embedded::walk) fn possible_builder(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    visitor.lookup(name).is_some_and(|binding| {
        binding.sql_builder
            || binding.variants.as_ref().is_some_and(|forms| {
                !forms.is_empty()
                    && forms
                        .iter()
                        .all(|form| form.fragment && !form.choices.is_empty())
            })
    })
}
