use crate::flow_index::FlowIndex;
use oxc_ast::ast::TryStatement;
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
            self.try_edges(stmt);
            if let Some(paths) = self.batch_paths() {
                // Deferred exits have not run through this visit of the finalizer.
                paths.unsupported |= paths.continuing.len() > continues
                    || (crossed_switch && !finalizer.body.is_empty());
            }
        }
    }

    fn pending_switch_breaks(&mut self) -> usize {
        self.batch_paths()
            .map_or(0, |paths| paths.switches.iter().map(Vec::len).sum())
    }
}
