//! Tracks local bindings whose initializer references a closed-domain binding,
//! so optional clause holes never treat domain-dependent tests as independent.
use super::ScopeVisitor;
use crate::embedded::walk::resolve::for_each_bound_name;
use oxc_ast::ast::{Expression, IdentifierReference, TSType, VariableDeclarator};
use oxc_ast_visit::Visit;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_domain_taint(&mut self, decl: &VariableDeclarator<'_>) {
        let Some(init) = decl.init.as_ref() else {
            return;
        };
        if !self.expr_references_domain(init) {
            return;
        }
        if let Some(frame) = self
            .literal_objects
            .closed
            .domains
            .domain_tainted
            .last_mut()
        {
            for_each_bound_name(&decl.id, &mut |name| {
                frame.insert(name.to_owned());
            });
        }
    }

    pub(in crate::embedded::walk) fn expr_references_domain(&self, expr: &Expression<'_>) -> bool {
        let mut finder = DomainRefFinder {
            visitor: self,
            found: false,
        };
        finder.visit_expression(expr);
        finder.found
    }

    fn name_is_domain_or_tainted(&self, name: &str) -> bool {
        let Some(scope) = self.domain_scope(name) else {
            return false;
        };
        let domains = self.domains();
        domains
            .frames
            .get(scope)
            .is_some_and(|frame| frame.contains_key(name))
            || domains
                .deferred
                .bindings
                .get(scope)
                .is_some_and(|frame| frame.contains_key(name))
            || domains
                .domain_tainted
                .get(scope)
                .is_some_and(|frame| frame.contains(name))
    }
}

struct DomainRefFinder<'a, 'b> {
    visitor: &'a ScopeVisitor<'b>,
    found: bool,
}

impl<'ast> Visit<'ast> for DomainRefFinder<'_, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'ast>) {}
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        if !self.found && self.visitor.name_is_domain_or_tainted(id.name.as_str()) {
            self.found = true;
        }
    }
}
