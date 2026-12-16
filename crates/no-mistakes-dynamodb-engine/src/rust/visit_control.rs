use super::RustCollector;
use syn::{visit::Visit, Expr};

impl RustCollector<'_> {
    pub(super) fn visit_control_boundary(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Break(node) => {
                syn::visit::visit_expr_break(self, node);
                self.record_break(node);
            }
            Expr::Async(node) => {
                // Creating a future does not guarantee it will be polled.
                self.push_block_scopes();
                self.visit_block(&node.block);
                self.pop_block_scopes();
            }
            Expr::Await(node) => {
                let Expr::Async(body) = &*node.base else {
                    return false;
                };
                self.visit_block(&body.block);
            }
            _ => return false,
        }
        true
    }
}
