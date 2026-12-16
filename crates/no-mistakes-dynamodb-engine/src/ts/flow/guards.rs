use super::super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ForStatement};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl FlowIndex {
    pub(in crate::ts) fn visit_guarded_loop_body<'a>(&mut self, stmt: &ForStatement<'a>) {
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
            self.set_body_truthy_guard(test);
        }
        self.visit_statement(&stmt.body);
        if let Some(paths) = self.batch_paths() {
            paths.truthy_at_entry = None;
        }
    }

    fn set_body_truthy_guard<'a>(&mut self, mut test: &'a Expression<'a>) {
        // The leftmost conjunct was evaluated on every path into the body.
        // Restrict the suffix to the recognized counter comparison, which
        // cannot replace the guarded request.
        if let Expression::LogicalExpression(expr) = unwrap_ast(test) {
            if expr.operator != LogicalOperator::And
                || !matches!(unwrap_ast(&expr.right), Expression::BinaryExpression(binary)
                    if matches!(unwrap_ast(&binary.left), Expression::UpdateExpression(step)
                        if step.argument.get_identifier_name().is_some_and(|id|
                            super::super::control_flow::name(&expr.left).as_deref()
                                != Some(id)))
                    && matches!(unwrap_ast(&binary.right), Expression::NumericLiteral(_)))
            {
                return;
            }
            test = &expr.left;
        }
        let Expression::Identifier(id) = unwrap_ast(test) else {
            return;
        };
        let request = self.request(id.name.as_str());
        if request.1.is_none() {
            return;
        }
        let Some(paths) = self.batch_paths() else {
            return;
        };
        paths.truthy_at_entry = Some(request);
    }

    pub(super) fn body_guard_proves_truth(&mut self, id: &str) -> bool {
        let request = self.request(id);
        self.batch_paths()
            .is_some_and(|paths| paths.truthy_at_entry.as_ref() == Some(&request))
    }
}
