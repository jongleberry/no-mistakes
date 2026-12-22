//! Tracks local bindings whose initializer or assignment references a
//! closed-domain binding, so optional clause holes never treat
//! domain-dependent tests as independent.
use super::ScopeVisitor;
use crate::embedded::walk::resolve::{for_each_bound_name, functions::reassigned};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, IdentifierReference,
    SimpleAssignmentTarget, TSType, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_domain_taint(&mut self, decl: &VariableDeclarator<'_>) {
        let tainted = decl
            .init
            .as_ref()
            .is_some_and(|init| self.expr_references_domain(init))
            || self.pattern_references_domain(&decl.id);
        if !tainted {
            return;
        }
        let mut names = Vec::new();
        for_each_bound_name(&decl.id, &mut |name| names.push(name.to_owned()));
        for name in names {
            self.mark_domain_tainted(&name);
        }
    }

    pub(in crate::embedded::walk) fn note_assignment_domain_taint(
        &mut self,
        assign: &AssignmentExpression<'_>,
    ) {
        if !self.expr_references_domain(&assign.right)
            && !self.assignment_target_references_domain(&assign.left)
        {
            return;
        }
        let mut names = Vec::new();
        reassigned::for_each_assigned_name(&assign.left, &mut |name| {
            names.push(name.to_owned());
        });
        for name in names {
            self.mark_domain_tainted(&name);
        }
    }

    fn mark_domain_tainted(&mut self, name: &str) {
        let scope = self.domain_scope(name);
        let frames = &mut self.literal_objects.closed.domains.domain_tainted;
        let frame = match scope {
            Some(index) => frames.get_mut(index),
            None => frames.last_mut(),
        };
        if let Some(frame) = frame {
            frame.insert(name.to_owned());
        }
    }

    pub(in crate::embedded::walk) fn expr_references_domain(&self, expr: &Expression<'_>) -> bool {
        let mut finder = DomainRefFinder::new(self);
        finder.visit_expression(expr);
        finder.found
    }

    fn pattern_references_domain(&self, pattern: &BindingPattern<'_>) -> bool {
        let mut finder = DomainRefFinder::new(self);
        finder.visit_binding_pattern(pattern);
        finder.found
    }

    fn assignment_target_references_domain(&self, target: &AssignmentTarget<'_>) -> bool {
        let mut finder = DomainRefFinder::new(self);
        finder.visit_assignment_target(target);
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

impl<'a, 'b> DomainRefFinder<'a, 'b> {
    fn new(visitor: &'a ScopeVisitor<'b>) -> Self {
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
