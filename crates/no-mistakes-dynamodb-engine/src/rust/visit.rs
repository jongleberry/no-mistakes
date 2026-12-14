use super::builder::{map_method_op, unwind_method_chain};
use super::builder_batch::count_vec_expr;
use super::{has_iterator_adapter, unwrap_return_call_line, RustCollector};
use crate::facts::{DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, ExprForLoop, ExprLoop, ExprReturn, ExprWhile, ItemFn, Local, Stmt};

impl<'a> RustCollector<'a> {
    fn visit_send_collect(&mut self, expr: &Expr) -> bool {
        let Expr::MethodCall(mc) = expr else {
            return false;
        };
        let terminal = mc.method.to_string();
        if !matches!(terminal.as_str(), "send" | "collect") {
            return false;
        }
        let is_collect = terminal == "collect";
        let (root, chain) = unwind_method_chain(expr);
        if has_iterator_adapter(&chain) {
            return false;
        }
        let chain_paginator = chain.iter().any(|(m, _, _)| *m == "into_paginator");
        if let Some((op, line)) = chain
            .iter()
            .find_map(|(m, _, l)| map_method_op(&m.to_string()).map(|op| (op, *l)))
        {
            if is_collect && !chain_paginator {
                return false;
            }
            let base =
                DynamoOperationFact::new(DynamoLanguage::Rust, self.rel_path.to_owned(), line, op);
            let built = self.build_chain_fact(base, &chain);
            self.finish_fact(built, &chain, chain_paginator);
            return true;
        }
        if let Expr::Path(p) = root {
            if let Some(id) = p.path.get_ident() {
                if let Some((saved, saved_pag)) = self.lookup_local_builder(&id.to_string()) {
                    if !is_collect || saved_pag || chain_paginator {
                        let built = self.build_chain_fact(saved, &chain);
                        self.finish_fact(built, &chain, saved_pag || chain_paginator);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn lookup_local_builder(&self, name: &str) -> Option<(DynamoOperationFact, bool)> {
        for scope in self.local_builder_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        None
    }

    fn bind_local_builder(&mut self, name: String, entry: Option<(DynamoOperationFact, bool)>) {
        if let Some(scope) = self.local_builder_scopes.last_mut() {
            scope.insert(name, entry);
        }
    }

    fn visit_wrapper_call(&mut self, expr: &Expr) -> bool {
        let Expr::Call(call) = expr else {
            return false;
        };
        let Expr::Path(p) = &*call.func else {
            return false;
        };
        let Some(ident) = p.path.get_ident() else {
            return false;
        };
        let name = ident.to_string();
        let op = self.wrapper_ops.get(&name).copied().or_else(|| {
            self.custom_wrappers
                .contains(&name)
                .then_some(DynamoOpKind::Unknown)
        });
        let Some(op) = op else {
            return false;
        };
        let mut fact = DynamoOperationFact::new(
            DynamoLanguage::Rust,
            self.rel_path.to_owned(),
            ident.span().start().line,
            op,
        );
        fact.via_wrapper = Some(name);
        self.finish_fact(fact, &[], false);
        true
    }
}

impl<'ast, 'a> Visit<'ast> for RustCollector<'a> {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        let prev = self.current_fn.clone();
        let prev_scopes = std::mem::replace(
            &mut self.local_builder_scopes,
            vec![rustc_hash::FxHashMap::default()],
        );
        self.current_fn = Some(node.sig.ident.to_string());
        let span = node.block.span();
        self.fn_bodies.push((span.start().line, span.end().line));
        visit::visit_item_fn(self, node);
        self.fn_bodies.pop();
        self.local_builder_scopes = prev_scopes;
        self.current_fn = prev;
    }

    fn visit_block(&mut self, node: &'ast Block) {
        self.local_builder_scopes
            .push(rustc_hash::FxHashMap::default());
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
        self.local_builder_scopes.pop();
    }

    fn visit_expr_return(&mut self, node: &'ast ExprReturn) {
        let prev = self.direct_return_call_line;
        self.direct_return_call_line = node.expr.as_deref().and_then(unwrap_return_call_line);
        visit::visit_expr_return(self, node);
        self.direct_return_call_line = prev;
    }

    fn visit_local(&mut self, node: &'ast Local) {
        if let (syn::Pat::Ident(pat), Some(init)) = (&node.pat, &node.init) {
            let name = pat.ident.to_string();
            if let Some(len) = count_vec_expr(&init.expr) {
                self.local_vecs.insert(name.clone(), len);
            }
            let (_, chain) = unwind_method_chain(&init.expr);
            if !has_iterator_adapter(&chain)
                && !chain
                    .iter()
                    .any(|(m, _, _)| matches!(m.to_string().as_str(), "send" | "collect"))
            {
                if let Some((op, line)) = chain
                    .iter()
                    .find_map(|(m, _, l)| map_method_op(&m.to_string()).map(|op| (op, *l)))
                {
                    let is_pag = chain.iter().any(|(m, _, _)| *m == "into_paginator");
                    let base = DynamoOperationFact::new(
                        DynamoLanguage::Rust,
                        self.rel_path.to_owned(),
                        line,
                        op,
                    );
                    let built = self.build_chain_fact(base, &chain);
                    self.bind_local_builder(name, Some((built, is_pag)));
                    return;
                }
            }
            visit::visit_local(self, node);
            self.bind_local_builder(name, None);
            return;
        }
        visit::visit_local(self, node);
    }

    fn visit_expr_for_loop(&mut self, node: &'ast ExprForLoop) {
        self.with_loop(node.span(), |this| visit::visit_expr_for_loop(this, node));
    }
    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        self.with_loop(node.span(), |this| visit::visit_expr_while(this, node));
    }
    fn visit_expr_loop(&mut self, node: &'ast ExprLoop) {
        self.with_loop(node.span(), |this| visit::visit_expr_loop(this, node));
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if self.visit_send_collect(expr) || self.visit_wrapper_call(expr) {
            return;
        }
        visit::visit_expr(self, expr);
    }
}
