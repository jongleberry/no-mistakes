//! The visitor-facing queries the assignment domain answers.

use super::ScopeVisitor;

impl ScopeVisitor<'_> {
    /// Whether a nested function may change what `name` holds before the call
    /// at `position` reads it.
    pub(in crate::embedded::walk) fn is_captured(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.is_captured(name, position)
    }

    /// Whether the binding of `name` at `position` is written anywhere after
    /// its declarator. The scan is lexical, so a shadowed same spelling does not
    /// write the binding.
    pub(in crate::embedded::walk) fn is_written(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.contains(name, position)
    }
}
