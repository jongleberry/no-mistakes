use super::super::literals::unwrap_ast;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{Expression, ForStatement, ForStatementInit};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl FlowIndex {
    pub(in crate::ts) fn visit_guarded_loop_body(&mut self, stmt: &ForStatement<'_>) {
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
            self.set_body_truthy_guard(test, stmt);
            if !matches!(unwrap_ast(test), Expression::BooleanLiteral(value) if value.value) {
                self.save_skipped_body(test);
            }
        }
        self.visit_statement(&stmt.body);
        if let Some(paths) = self.batch_paths() {
            paths.truthy_at_entry = None;
        }
    }

    fn set_body_truthy_guard<'a>(
        &mut self,
        mut test: &'a Expression<'a>,
        stmt: &'a ForStatement<'a>,
    ) {
        if let Expression::LogicalExpression(expr) = unwrap_ast(test) {
            if expr.operator != LogicalOperator::And || !self.counter_comparison(expr, stmt) {
                return;
            }
            test = &expr.left;
        }
        let Expression::Identifier(id) = unwrap_ast(test) else {
            return;
        };
        let request = self.request(id.name.as_str());
        if request
            .1
            .is_none_or(|position| self.escaped_var_guards.contains(&position))
        {
            return;
        }
        let Some(paths) = self.batch_paths() else {
            return;
        };
        paths.truthy_at_entry = Some(request);
    }

    fn counter_comparison(
        &self,
        guard: &oxc_ast::ast::LogicalExpression<'_>,
        stmt: &ForStatement<'_>,
    ) -> bool {
        use super::super::bounds::increment;
        use oxc_syntax::operator::BinaryOperator::{LessEqualThan, LessThan};
        let Expression::BinaryExpression(test) = unwrap_ast(&guard.right) else {
            return false;
        };
        if !matches!(test.operator, LessThan | LessEqualThan)
            || !match unwrap_ast(&test.right) {
                Expression::NumericLiteral(_) => true,
                Expression::Identifier(id) => {
                    self.binding(id.name.as_str()) == Some(Binding::NumericConstant)
                }
                _ => false,
            }
        {
            return false;
        }
        let counter = unwrap_ast(&test.left);
        let id = match counter {
            Expression::Identifier(id)
                if stmt.update.as_ref().and_then(increment) == Some(id.name.as_str()) =>
            {
                id.name.as_str()
            }
            _ => {
                let Some(id) = increment(counter) else {
                    return false;
                };
                id
            }
        };
        let Some(ForStatementInit::VariableDeclaration(init)) = &stmt.init else {
            return false;
        };
        super::super::control_flow::name(&guard.left).as_deref() != Some(id)
            && init.declarations.iter().any(|decl| {
                decl.id
                    .get_binding_identifier()
                    .is_some_and(|binding| binding.name == id)
                    && matches!(
                        decl.init.as_ref().map(unwrap_ast),
                        Some(Expression::NumericLiteral(_))
                    )
            })
    }

    pub(super) fn body_guard_proves_truth(&mut self, id: &str) -> bool {
        let request = self.request(id);
        self.batch_paths()
            .is_some_and(|paths| paths.truthy_at_entry.as_ref() == Some(&request))
    }
}
