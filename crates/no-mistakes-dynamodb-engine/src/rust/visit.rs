use super::bindings::unwrap_return_call_line;
use super::RustCollector;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Block, Expr, ExprAssign, ExprClosure, ExprForLoop, ExprIf, ExprLoop, ExprReturn,
    ExprWhile, ImplItemFn, ItemFn, ItemImpl, ItemMod, Local, Stmt,
};

impl<'ast, 'a> Visit<'ast> for RustCollector<'a> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        self.mod_stack.push(node.ident.to_string());
        visit::visit_item_mod(self, node);
        self.mod_stack.pop();
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        let prev = self.current_impl_type.clone();
        self.current_impl_type = self
            .client_ctx
            .impl_self_type_key(&node.self_ty, &self.mod_stack);
        visit::visit_item_impl(self, node);
        self.current_impl_type = prev;
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        self.with_fn_scopes(&node.sig, node.block.span(), |this| {
            visit::visit_item_fn(this, node);
        });
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        self.with_fn_scopes(&node.sig, node.block.span(), |this| {
            visit::visit_impl_item_fn(this, node);
        });
    }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        self.push_block_scopes();
        self.bind_closure_inputs(node.inputs.iter());
        visit::visit_expr_closure(self, node);
        self.pop_block_scopes();
    }

    fn visit_block(&mut self, node: &'ast Block) {
        self.push_block_scopes();
        let len = node.stmts.len();
        for (idx, stmt) in node.stmts.iter().enumerate() {
            let is_tail = idx + 1 == len;
            let tail_line = is_tail
                .then(|| match stmt {
                    Stmt::Expr(expr, None) => unwrap_return_call_line(expr),
                    _ => None,
                })
                .flatten();
            if tail_line.is_some() {
                let prev = self.direct_return_call_line;
                self.direct_return_call_line = tail_line;
                visit::visit_stmt(self, stmt);
                self.direct_return_call_line = prev;
            } else {
                visit::visit_stmt(self, stmt);
            }
        }
        self.pop_block_scopes();
    }

    fn visit_expr_return(&mut self, node: &'ast ExprReturn) {
        let prev = self.direct_return_call_line;
        self.direct_return_call_line = node.expr.as_deref().and_then(unwrap_return_call_line);
        visit::visit_expr_return(self, node);
        self.direct_return_call_line = prev;
    }

    fn visit_local(&mut self, node: &'ast Local) {
        self.handle_local(node);
    }

    fn visit_arm(&mut self, node: &'ast Arm) {
        self.push_block_scopes();
        self.shadow_pat(&node.pat);
        visit::visit_arm(self, node);
        self.pop_block_scopes();
    }

    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        self.push_block_scopes();
        if let Expr::Let(expr_let) = &*node.cond {
            self.visit_expr(&expr_let.expr);
            self.shadow_pat(&expr_let.pat);
        } else {
            self.visit_expr(&node.cond);
        }
        self.visit_block(&node.then_branch);
        self.pop_block_scopes();
        if let Some((_, else_branch)) = &node.else_branch {
            self.visit_expr(else_branch);
        }
    }

    fn visit_expr_assign(&mut self, node: &'ast ExprAssign) {
        visit::visit_expr_assign(self, node);
        self.record_assign_binding(node);
    }

    fn visit_expr_for_loop(&mut self, node: &'ast ExprForLoop) {
        self.visit_expr(&node.expr);
        self.push_block_scopes();
        self.shadow_pat(&node.pat);
        self.with_loop(node.span(), |this| visit::visit_block(this, &node.body));
        self.pop_block_scopes();
    }

    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        self.push_block_scopes();
        if let Expr::Let(expr_let) = &*node.cond {
            self.visit_expr(&expr_let.expr);
            self.shadow_pat(&expr_let.pat);
            self.with_loop(node.span(), |this| visit::visit_block(this, &node.body));
        } else {
            self.with_loop(node.span(), |this| visit::visit_expr_while(this, node));
        }
        self.pop_block_scopes();
    }

    fn visit_expr_loop(&mut self, node: &'ast ExprLoop) {
        self.with_loop(node.span(), |this| visit::visit_expr_loop(this, node));
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.invalidate_mutated_vec(expr);
        if self.visit_send_collect(expr) || self.visit_wrapper_call(expr) {
            return;
        }
        visit::visit_expr(self, expr);
    }
}
