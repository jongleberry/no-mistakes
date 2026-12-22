//! Tracks local bindings whose initializer, default, or assignment depends on
//! a closed-domain binding or a row-selecting operand, so optional clause holes
//! never treat domain-dependent tests as independent.
mod refs;
mod seed;
use super::ScopeVisitor;
use crate::embedded::walk::resolve::{for_each_bound_name, functions::reassigned};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, FormalParameters,
    SimpleAssignmentTarget, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use refs::DomainRefFinder;

#[derive(Default)]
pub(in crate::embedded::walk) struct Taint {
    frames: Vec<FxHashSet<String>>,
    pub(in crate::embedded::walk) condition_depth: usize,
}

impl Taint {
    pub(super) fn push(&mut self) {
        self.frames.push(Default::default());
    }

    pub(super) fn pop(&mut self) {
        self.frames.pop();
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn with_domain_condition(
        &mut self,
        tainted: bool,
        walk: impl FnOnce(&mut Self),
    ) {
        if tainted {
            self.literal_objects.closed.domains.taint.condition_depth += 1;
        }
        walk(self);
        if tainted {
            self.literal_objects.closed.domains.taint.condition_depth -= 1;
        }
    }

    pub(in crate::embedded::walk) fn note_parameter_domain_taint(
        &mut self,
        params: &FormalParameters<'_>,
    ) {
        for param in &params.items {
            let tainted = param
                .initializer
                .as_ref()
                .is_some_and(|init| self.expr_references_domain(init))
                || self.pattern_references_domain(&param.pattern);
            if tainted {
                self.mark_pattern_domain_tainted(&param.pattern);
            }
        }
    }

    pub(in crate::embedded::walk) fn note_domain_taint(&mut self, decl: &VariableDeclarator<'_>) {
        let tainted = decl
            .init
            .as_ref()
            .is_some_and(|init| self.expr_references_domain(init))
            || self.pattern_references_domain(&decl.id);
        if tainted {
            self.mark_pattern_domain_tainted(&decl.id);
            return;
        }
        if self.domains().taint.condition_depth == 0 || decl.init.is_none() {
            return;
        }
        // A hoisted `var` initialized under a domain-dependent condition escapes
        // its block to an enclosing scope, just like an assignment.
        let current_scope = self.scopes.len().saturating_sub(1);
        let mut names = Vec::new();
        for_each_bound_name(&decl.id, &mut |name| names.push(name.to_owned()));
        for name in names {
            if self
                .domain_scope(&name)
                .is_some_and(|scope| scope < current_scope)
            {
                self.mark_domain_tainted(&name);
            }
        }
    }

    pub(in crate::embedded::walk) fn note_assignment_domain_taint(
        &mut self,
        assign: &AssignmentExpression<'_>,
    ) {
        let tainted = self.domains().taint.condition_depth > 0
            || self.expr_references_domain(&assign.right)
            || self.assignment_target_references_domain(&assign.left);
        if !tainted {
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

    pub(in crate::embedded::walk) fn note_update_domain_taint(
        &mut self,
        expr: &UpdateExpression<'_>,
    ) {
        if self.domains().taint.condition_depth == 0 {
            return;
        }
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument {
            let name = id.name.to_string();
            self.mark_domain_tainted(&name);
        }
    }

    fn mark_pattern_domain_tainted(&mut self, pattern: &BindingPattern<'_>) {
        let mut names = Vec::new();
        for_each_bound_name(pattern, &mut |name| names.push(name.to_owned()));
        for name in names {
            self.mark_domain_tainted(&name);
        }
    }

    pub(super) fn mark_domain_tainted(&mut self, name: &str) {
        let scope = self.domain_scope(name);
        let frames = &mut self.literal_objects.closed.domains.taint.frames;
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

    pub(super) fn name_is_domain_or_tainted(&self, name: &str) -> bool {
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
                .taint
                .frames
                .get(scope)
                .is_some_and(|frame| frame.contains(name))
    }
}
