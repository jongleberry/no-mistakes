//! Guarded narrowings overlay the declared domain without erasing it.
use super::{Domain, RefinedDomain, ScopeVisitor};

impl ScopeVisitor<'_> {
    /// Overlay one guarded narrowing without erasing the declared domain a
    /// read outside the guard still uses. A second independent narrowing of
    /// the same binding cannot pair it with either decision, so it poisons the
    /// overlay and leaves the declared domain in force.
    pub(super) fn refine_domain(&mut self, scope: usize, name: &str, domain: Domain) {
        let written = self
            .literal_objects
            .closed
            .domains
            .reassigned
            .contains(name);
        let domains = &mut self.literal_objects.closed.domains;
        if written
            || domains
                .refinement_conflicts
                .get(&scope)
                .is_some_and(|names| names.contains(name))
        {
            return;
        }
        let refinements = domains.refinements.entry(scope).or_default();
        if refinements.contains_key(name) {
            refinements.remove(name);
            domains
                .refinement_conflicts
                .entry(scope)
                .or_default()
                .insert(name.to_owned());
            return;
        }
        refinements.insert(
            name.to_owned(),
            RefinedDomain {
                domain,
                function_depth: self.function_scopes.len(),
            },
        );
    }
}
