use super::futures::operand;
use super::RustCollector;
use syn::{visit::Visit, Expr, Stmt};

impl RustCollector<'_> {
    pub(in crate::rust) fn stopped(&self) -> bool {
        self.local_builder_scopes.last().expect("scope").stopped
    }

    pub(in crate::rust) fn stop_path(&mut self) {
        self.local_builder_scopes.last_mut().expect("scope").stopped = true;
    }

    pub(in crate::rust) fn visit_condition(&mut self, node: &syn::ExprIf) {
        if let Expr::Let(expr_let) = &*node.cond {
            self.visit_expr(&expr_let.expr);
            self.push_block_scopes();
            self.shadow_pat(&expr_let.pat);
            self.bind_filled_cell(&expr_let.pat, &expr_let.expr);
        } else {
            self.visit_expr(&node.cond);
            self.push_block_scopes();
            self.shadow_chain(&node.cond);
        }
    }

    // Capture the result while each arm still owns its writes. A later
    // question mark may send the two arms to different continuations.
    pub(super) fn visit_completion_block(&mut self, block: &syn::Block) {
        self.push_item_scopes(block);
        for (i, stmt) in block.stmts.iter().enumerate() {
            if self.stopped() && !matches!(stmt, syn::Stmt::Item(_)) {
                continue;
            }
            if let Stmt::Expr(expr, None) = stmt {
                if i + 1 == block.stmts.len() {
                    let prev = self.direct_return_call_line;
                    if self.in_return_position {
                        self.direct_return_call_line =
                            super::super::bindings::unwrap_return_call_line(expr);
                    }
                    self.visit_completion(expr);
                    self.direct_return_call_line = prev;
                    self.take_branch();
                    return;
                }
            }
            let prev = self.in_return_position;
            self.in_return_position = false;
            self.visit_stmt(stmt);
            self.in_return_position = prev;
        }
        self.record_return(None);
        self.take_branch();
    }

    fn visit_completion(&mut self, expr: &Expr) {
        match operand(expr) {
            Expr::If(node) => {
                self.visit_condition(node);
                self.visit_completion_block(&node.then_branch);
                self.take_branch();
                if let Some((_, other)) = &node.else_branch {
                    self.visit_completion(other);
                } else {
                    self.record_return(None);
                }
            }
            Expr::Block(block) => self.visit_completion_block(&block.block),
            Expr::Await(_) if self.apply_await(expr, true) => self.record_return(None),
            _ => {
                self.visit_expr(expr);
                self.record_return(Some(expr));
            }
        }
    }
}
