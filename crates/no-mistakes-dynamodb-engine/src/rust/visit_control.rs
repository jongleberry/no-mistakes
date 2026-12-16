use super::RustCollector;
use syn::{visit::Visit, Expr};

impl RustCollector<'_> {
    pub(super) fn visit_control_boundary(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Try(node) => {
                syn::visit::visit_expr_try(self, node);
                self.record_exit(None);
            }
            Expr::Break(node) => {
                syn::visit::visit_expr_break(self, node);
                self.record_break(node);
            }
            Expr::Async(node) => {
                // Creating a future does not guarantee it will be polled.
                self.start_return_scope();
                self.visit_block(&node.block);
                self.pop_block_scopes();
            }
            Expr::Await(node) => {
                let Some(writes) = self.future_writes(&node.base) else {
                    return false;
                };
                for (name, entry) in writes {
                    self.assign_local_builder(&name, entry);
                }
            }
            _ => return false,
        }
        true
    }
}
