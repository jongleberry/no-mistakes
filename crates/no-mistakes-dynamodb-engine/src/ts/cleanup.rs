use super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{AssignmentTarget, Expression, Statement, TryStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(super) fn try_edges(&mut self, stmt: &TryStatement<'_>) {
        if let Some(scope) = self.active() {
            scope.protected_depth += 1;
            scope.retry |= stmt.handler.is_some();
        }
        self.visit_block_statement(&stmt.block);
        if let Some(handler) = &stmt.handler {
            self.visit_catch_clause(handler);
        }
        if let Some(scope) = self.active() {
            scope.protected_depth -= 1;
        }
        let Some(block) = &stmt.finalizer else { return };
        // A continue inside this finalizer skips its remaining writes.
        let protected = oxc_span::Span::new(stmt.span.start, block.span.start);
        self.with_cleanup(protected, |flow| {
            flow.push();
            for statement in &block.body {
                flow.visit_statement(statement);
                // Any possible write invalidates a saved continue. Only a direct
                // assignment proves a replacement on every path through finally.
                let Statement::ExpressionStatement(expr) = statement else {
                    continue;
                };
                let Expression::AssignmentExpression(assign) = unwrap_ast(&expr.expression) else {
                    continue;
                };
                let AssignmentTarget::AssignmentTargetIdentifier(target) = &assign.left else {
                    continue;
                };
                let request = flow.request(target.name.as_str());
                if let Some(scope) = flow.active().filter(|_| assign.operator.is_assign()) {
                    if let Some(&value) = scope.copies.get(&request) {
                        for (at, edge) in &mut scope.carried {
                            if (protected.start as usize..protected.end as usize).contains(at) {
                                edge.insert(request.clone(), value);
                            }
                        }
                    }
                }
            }
            flow.pop();
        });
    }
}
