use super::{assignment::assignment_target_names, binding_names, ClientHttpVisitor};
use oxc_ast::ast::{AssignmentExpression, Expression, IdentifierReference, VariableDeclarator};

impl ClientHttpVisitor<'_> {
    pub(super) fn declared_loader(&self, id: &IdentifierReference<'_>) -> Option<bool> {
        let facts = self.boundary?;
        facts
            .scope
            .get_reference(id.reference_id.get()?)
            .symbol_id()?;
        if facts.non_loaders.contains(&id.span.start) || self.scopes.parameter_shadows_require() {
            return None;
        }
        Some(facts.loaders.contains(&id.span.start))
    }

    // Follow only the receiver and recognized interop wrappers, never an
    // arbitrary argument to an otherwise definite call.
    pub(super) fn uncertain_expr(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => self.scopes.uncertain(&id.name),
            Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                Expression::Identifier(id) if id.name == "require" => {
                    self.declared_loader(id) == Some(false)
                }
                Expression::Identifier(id)
                    if super::modules::is_commonjs_interop_wrapper(&id.name) =>
                {
                    call.arguments
                        .first()
                        .and_then(|arg| arg.as_expression())
                        .is_some_and(|arg| self.uncertain_expr(arg))
                }
                callee => self.uncertain_expr(callee),
            },
            other => other
                .as_member_expression()
                .is_some_and(|m| self.uncertain_expr(m.object())),
        }
    }

    pub(super) fn update_assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        let uncertain = self.uncertain_expr(&assignment.right);
        self.update_client_assignment(assignment);
        if uncertain {
            for name in assignment_target_names(&assignment.left) {
                self.scopes.mark_uncertain(name);
            }
        }
    }

    pub(super) fn record_declaration(&mut self, decl: &VariableDeclarator<'_>) {
        if let Some(init) = decl.init.as_ref() {
            self.record_binding(decl, init);
            let uncertain = self.uncertain_expr(init);
            if self.client_factory_method_expr(init) {
                for name in binding_names(&decl.id) {
                    self.add_client_factory_callee_name(name);
                }
            } else if self.client_object_method_expr(init) {
                for name in binding_names(&decl.id) {
                    self.add_client_callee_name(name);
                }
            } else if self.client_expr(init) {
                self.add_client_bindings_from_pattern(&decl.id);
            } else {
                self.mark_binding_pattern_shadowed(&decl.id);
            }
            if uncertain {
                for name in binding_names(&decl.id) {
                    self.scopes.mark_uncertain(name);
                }
            }
        } else {
            self.mark_binding_pattern_shadowed(&decl.id);
        }
    }
}
