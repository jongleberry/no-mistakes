use super::{assignment::assignment_target_names, binding_names, ClientHttpVisitor};
use oxc_ast::ast::{Expression, ForStatementLeft, IfStatement, Statement};
use oxc_ast_visit::Visit;

impl<'a> ClientHttpVisitor<'a> {
    pub(super) fn visit_branches(&mut self, stmt: &IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let mut other = self.scopes.results();
        self.visit_statement(&stmt.consequent);
        if let Some(alternate) = &stmt.alternate {
            self.scopes.swap_results(&mut other);
            self.visit_statement(alternate);
        }
        self.scopes.join_results(other);
    }

    pub(super) fn visit_counted_loop(&mut self, stmt: &oxc_ast::ast::ForStatement<'a>) {
        self.enter_scope(false);
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
        }
        self.visit_optional_body(&stmt.body, stmt.update.as_ref());
        self.leave_scope();
    }

    pub(super) fn visit_optional_body(
        &mut self,
        body: &Statement<'a>,
        update: Option<&Expression<'a>>,
    ) {
        let before = self.scopes.results();
        self.visit_statement(body);
        if let Some(expr) = update {
            self.visit_expression(expr);
        }
        self.scopes.join_results(before);
    }

    pub(super) fn visit_iteration(
        &mut self,
        left: &ForStatementLeft<'a>,
        right: &Expression<'a>,
        body: &Statement<'a>,
    ) {
        self.enter_scope(false);
        self.visit_expression(right);
        // The iterable can be empty. The write is definite inside the loop only.
        let before = self.scopes.results();
        self.visit_for_statement_left(left);
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            for binding in &decl.declarations {
                for name in binding_names(&binding.id) {
                    self.scopes.clear_result(&name, decl.kind.is_var());
                }
            }
        } else {
            let target = left.to_assignment_target();
            self.note_reassignment(target);
            for name in assignment_target_names(target) {
                self.assign_shadow_name(name);
            }
        }
        self.visit_statement(body);
        self.leave_scope();
        self.scopes.join_results(before);
    }
}
