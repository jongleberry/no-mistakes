use super::RustCollector;
use syn::{visit::Visit, Expr};

impl RustCollector<'_> {
    pub(super) fn visit_control_boundary(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Try(node) => {
                if !self.apply_await(&node.expr, true) {
                    syn::visit::visit_expr_try(self, node);
                    self.record_exit(None, true);
                }
            }
            Expr::Break(node) => {
                syn::visit::visit_expr_break(self, node);
                self.record_exit(Some(node.label.as_ref()), false);
                self.stop_path();
            }
            Expr::Block(node) if node.label.is_some() => {
                self.begin_loop(node.label.as_ref(), true);
                self.visit_block(&node.block);
                self.finish_loop(false);
            }
            Expr::Continue(node) => {
                self.record_exit(Some(node.label.as_ref()), true);
                self.stop_path();
            }
            Expr::Async(node) => {
                // Creating a future does not guarantee it will be polled.
                self.start_return_scope();
                self.visit_block(&node.block);
                self.pop_block_scopes();
            }
            Expr::Await(_) => return self.apply_await(expr, false),
            _ => return false,
        }
        true
    }
}
