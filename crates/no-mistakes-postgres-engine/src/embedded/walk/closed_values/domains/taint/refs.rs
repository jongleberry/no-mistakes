//! AST reference finder for closed-domain and domain-tainted bindings.
use super::super::ScopeVisitor;
use oxc_ast::ast::{IdentifierReference, SimpleAssignmentTarget, TSType};
use oxc_ast_visit::{walk, Visit};

pub(super) struct DomainRefFinder<'a, 'b> {
    visitor: &'a ScopeVisitor<'b>,
    pub(super) found: bool,
}

impl<'a, 'b> DomainRefFinder<'a, 'b> {
    pub(super) fn new(visitor: &'a ScopeVisitor<'b>) -> Self {
        Self {
            visitor,
            found: false,
        }
    }
}

impl<'ast> Visit<'ast> for DomainRefFinder<'_, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'ast>) {}
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'ast>) {
        if !matches!(
            target,
            SimpleAssignmentTarget::AssignmentTargetIdentifier(_)
        ) {
            walk::walk_simple_assignment_target(self, target);
        }
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        if !self.found && self.visitor.name_is_domain_or_tainted(id.name.as_str()) {
            self.found = true;
        }
    }
}
