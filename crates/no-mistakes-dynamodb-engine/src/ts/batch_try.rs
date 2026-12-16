use super::literals::unwrap_ast;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{AssignmentTarget, Expression, Statement, TryStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(super) fn walk_batch_try<'a>(&mut self, stmt: &TryStatement<'a>) {
        if let Some(scope) = self.active() {
            scope.protected_depth += 1;
            scope.retry |= stmt.handler.is_some();
            scope.batch_paths.unsupported |= stmt.handler.is_some();
        }
        let continues = self.batch_paths().map_or(0, |paths| paths.continuing.len());
        let switch_breaks = self.pending_switch_breaks();
        self.visit_block_statement(&stmt.block);
        if let Some(handler) = &stmt.handler {
            self.visit_catch_clause(handler);
        }
        if let Some(scope) = self.active() {
            scope.protected_depth -= 1;
        }
        let crossed_switch = self.pending_switch_breaks() > switch_breaks;
        if let Some(finalizer) = &stmt.finalizer {
            // Straight-line assignments preserve path order and count. Run just
            // the protected continues through them alongside normal fallthrough.
            let split = self.batch_paths().and_then(|paths| {
                paths.unsupported |= crossed_switch && !finalizer.body.is_empty();
                if paths.continuing.len() <= continues || paths.unsupported {
                    return None;
                }
                if !finalizer.body.iter().all(direct_assignment) {
                    paths.unsupported = true;
                    return None;
                }
                let split = paths.live.len();
                paths.live.extend(paths.continuing.drain(continues..));
                Some(split)
            });
            self.try_edges(stmt);
            if let (Some(split), Some(paths)) = (split, self.batch_paths()) {
                paths.continuing.extend(paths.live.drain(split..));
            }
        }
    }

    pub(super) fn path_field(&self, name: &str, field: &str) -> Option<Binding> {
        let value = self.field(name, field)?;
        // A protected block's binding overlay has been popped by the time
        // finally runs. Its paths still know whether the alias was replaced.
        if let (Binding::Subset(call), Some(key)) = (value, self.current) {
            let paths = &self.loops[&key].batch_paths;
            if paths.guard
                && !paths.unsupported
                && !paths.live.is_empty()
                && !paths.proves_binding(&self.request(name), Binding::Call(call))
            {
                return None;
            }
        }
        Some(value)
    }

    fn pending_switch_breaks(&mut self) -> usize {
        self.batch_paths()
            .map_or(0, |paths| paths.switches.iter().map(Vec::len).sum())
    }
}

fn direct_assignment(stmt: &Statement<'_>) -> bool {
    let Statement::ExpressionStatement(expr) = stmt else {
        return false;
    };
    let Expression::AssignmentExpression(assign) = unwrap_ast(&expr.expression) else {
        return false;
    };
    assign.operator.is_assign()
        && matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
        && match unwrap_ast(&assign.right) {
            Expression::Identifier(_) => true,
            Expression::StaticMemberExpression(member) => {
                matches!(unwrap_ast(&member.object), Expression::Identifier(_))
            }
            _ => false,
        }
}
