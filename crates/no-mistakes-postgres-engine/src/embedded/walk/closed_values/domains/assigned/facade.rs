//! The visitor-facing queries the assignment domain answers.

use super::ScopeVisitor;

impl super::Assigned {
    pub(super) fn record_identifier(&mut self, position: u32) {
        self.sites.insert(position, self.current);
        if self.deferred_inits != 0 {
            self.field_reads.insert(position, self.deferred_inits);
        }
    }
}

impl ScopeVisitor<'_> {
    /// Construction can observe later writes to outer bindings. Locals created
    /// inside the initializer itself are already in construction order.
    pub(in crate::embedded::walk) fn field_captures(&self, name: &str, position: u32) -> bool {
        let scan = &self.domains().reassigned;
        scan.field_reads
            .get(&position)
            .is_some_and(|&first_local| scan.owner(scan.sites[&position], name) < first_local)
    }

    /// Whether a nested function may change what `name` holds before the call
    /// at `position` reads it.
    pub(in crate::embedded::walk) fn is_captured(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.is_captured(name, position)
    }

    /// Whether a nested function mutates, rebinds, or passes the binding of
    /// `name` at `position` into a call — the references whose ordering a
    /// callback makes unknowable.
    pub(in crate::embedded::walk) fn capture_mutated(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.capture_mutated(name, position)
    }

    /// Whether the binding of `name` at `position` is written anywhere after
    /// its declarator. The scan is lexical, so a shadowed same spelling does not
    /// write the binding.
    pub(in crate::embedded::walk) fn is_written(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.contains(name, position)
    }

    /// Whether `name` at `position` resolves to a binding the file declares in
    /// its top-level scope. Only a nested closure can capture a frame's locals;
    /// a top-level function reaches module scope alone.
    pub(in crate::embedded::walk) fn binds_at_top_level(&self, name: &str, position: u32) -> bool {
        let scan = &self.domains().reassigned;
        scan.sites.get(&position).is_some_and(|&scope| {
            scan.owner(scope, name) == 0 && scan.scopes[0].names.contains(name)
        })
    }
}
