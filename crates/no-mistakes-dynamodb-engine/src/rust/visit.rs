use super::bindings::unwrap_return_call_line;
use super::RustCollector;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Block, Expr, ExprAssign, ExprClosure, ExprForLoop, ExprIf, ExprLoop, ExprReturn,
    ExprWhile, ImplItemFn, ItemFn, ItemImpl, ItemMod, ItemUse, Local, Stmt,
};

impl<'ast, 'a> Visit<'ast> for RustCollector<'a> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        self.mod_stack.push(node.ident.to_string());
        let saved = std::mem::take(&mut self.block_use_scopes);
        visit::visit_item_mod(self, node);
        self.block_use_scopes = saved;
        self.mod_stack.pop();
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        if let Some(scope) = self.block_use_scopes.last_mut() {
            self.client_ctx
                .record_block_use(&node.tree, &self.mod_stack, scope);
        }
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
            let prev = this.in_return_position;
            this.in_return_position = true;
            visit::visit_item_fn(this, node);
            this.in_return_position = prev;
        });
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        self.with_fn_scopes(&node.sig, node.block.span(), |this| {
            let prev = this.in_return_position;
            this.in_return_position = true;
            visit::visit_impl_item_fn(this, node);
            this.in_return_position = prev;
        });
    }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        self.start_return_scope();
        self.bind_closure_inputs(node.inputs.iter());
        let prev_ret = self.in_return_position;
        let prev_line = self.direct_return_call_line;
        self.in_return_position = true;
        self.direct_return_call_line = unwrap_return_call_line(&node.body);
        visit::visit_expr_closure(self, node);
        self.direct_return_call_line = prev_line;
        self.in_return_position = prev_ret;
        self.pop_block_scopes();
    }

    fn visit_block(&mut self, node: &'ast Block) {
        self.push_block_scopes();
        let block_in_return = self.in_return_position;
        let len = node.stmts.len();
        for (idx, stmt) in node.stmts.iter().enumerate() {
            let returns = block_in_return && idx + 1 == len && matches!(stmt, Stmt::Expr(_, None));
            self.in_return_position = returns;
            let tail_line = if returns {
                match stmt {
                    Stmt::Expr(expr, None) => unwrap_return_call_line(expr),
                    _ => None,
                }
            } else {
                None
            };
            let prev = self.direct_return_call_line;
            self.direct_return_call_line = tail_line;
            visit::visit_stmt(self, stmt);
            self.direct_return_call_line = prev;
        }
        self.in_return_position = block_in_return;
        self.finish_block();
    }

    fn visit_expr_return(&mut self, node: &'ast ExprReturn) {
        let prev_ret = self.in_return_position;
        let prev = self.direct_return_call_line;
        self.in_return_position = true;
        self.direct_return_call_line = node.expr.as_deref().and_then(unwrap_return_call_line);
        visit::visit_expr_return(self, node);
        self.record_exit(None, super::scope::is_residual(node.expr.as_deref()));
        self.direct_return_call_line = prev;
        self.in_return_position = prev_ret;
    }

    fn visit_local(&mut self, node: &'ast Local) {
        let prev = self.in_return_position;
        self.in_return_position = false;
        self.handle_local(node);
        self.in_return_position = prev;
    }

    fn visit_arm(&mut self, node: &'ast Arm) {
        self.push_block_scopes();
        self.shadow_pat(&node.pat);
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        self.visit_pat(&node.pat);
        self.in_return_position = prev_ret;
        self.visit_expr(&node.body);
        self.in_return_position = prev_ret;
        self.pop_block_scopes();
    }

    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        if let Expr::Let(expr_let) = &*node.cond {
            self.visit_expr(&expr_let.expr);
            self.push_block_scopes();
            self.shadow_pat(&expr_let.pat);
        } else {
            self.visit_expr(&node.cond);
            self.push_block_scopes();
        }
        self.in_return_position = prev_ret;
        self.visit_block(&node.then_branch);
        let then_writes = self.take_branch();
        self.push_block_scopes();
        if let Some((_, else_branch)) = &node.else_branch {
            self.in_return_position = prev_ret;
            self.visit_expr(else_branch);
        }
        let else_writes = self.take_branch();
        self.finish_if(node, then_writes, else_writes);
        self.in_return_position = prev_ret;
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
        self.begin_loop(node);
        self.with_loop(node.span(), |this| visit::visit_expr_loop(this, node));
        self.finish_loop();
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if self.visit_control_boundary(expr) {
            return;
        }
        self.invalidate_mutated_vec(expr);
        if self.visit_send_collect(expr) || self.visit_wrapper_call(expr) {
            return;
        }
        let prev_ret = self.in_return_position;
        if !matches!(
            expr,
            Expr::Block(_)
                | Expr::If(_)
                | Expr::Match(_)
                | Expr::Paren(_)
                | Expr::Unsafe(_)
                | Expr::Await(_)
                | Expr::Try(_)
                | Expr::Async(_)
        ) {
            self.in_return_position = false;
        }
        visit::visit_expr(self, expr);
        self.in_return_position = prev_ret;
    }
}
