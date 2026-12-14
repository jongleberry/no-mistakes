use super::builder::{map_method_op, unwind_method_chain};
use super::builder_batch::count_vec_expr;
use super::RustCollector;
use crate::facts::{DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, ExprForLoop, ExprLoop, ExprWhile, ItemFn, Local};

impl<'a> RustCollector<'a> {
    fn visit_send_collect(&mut self, expr: &Expr) -> bool {
        let Expr::MethodCall(mc) = expr else {
            return false;
        };
        if !matches!(mc.method.to_string().as_str(), "send" | "collect") {
            return false;
        }
        let (root, chain) = unwind_method_chain(expr);
        if let Some((op, line)) = chain
            .iter()
            .find_map(|(m, _, l)| map_method_op(&m.to_string()).map(|op| (op, *l)))
        {
            let base =
                DynamoOperationFact::new(DynamoLanguage::Rust, self.rel_path.to_owned(), line, op);
            let built = self.build_chain_fact(base, &chain);
            self.finish_fact(built, &chain);
            return true;
        }
        if let Expr::Path(p) = root {
            if let Some(saved) = p
                .path
                .get_ident()
                .and_then(|id| self.local_builders.get(&id.to_string()).cloned())
            {
                let built = self.build_chain_fact(saved, &chain);
                self.finish_fact(built, &chain);
                return true;
            }
        }
        false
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
        self.finish_fact(fact, &[]);
        true
    }
}

impl<'ast, 'a> Visit<'ast> for RustCollector<'a> {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        let prev = self.current_fn.clone();
        self.current_fn = Some(node.sig.ident.to_string());
        let span = node.block.span();
        self.fn_bodies.push((span.start().line, span.end().line));
        visit::visit_item_fn(self, node);
        self.fn_bodies.pop();
        self.current_fn = prev;
    }

    fn visit_local(&mut self, node: &'ast Local) {
        if let (syn::Pat::Ident(pat), Some(init)) = (&node.pat, &node.init) {
            let name = pat.ident.to_string();
            if let Some(len) = count_vec_expr(&init.expr) {
                self.local_vecs.insert(name.clone(), len);
            }
            let (_, chain) = unwind_method_chain(&init.expr);
            if !chain
                .iter()
                .any(|(m, _, _)| matches!(m.to_string().as_str(), "send" | "collect"))
            {
                if let Some((op, line)) = chain
                    .iter()
                    .find_map(|(m, _, l)| map_method_op(&m.to_string()).map(|op| (op, *l)))
                {
                    let base = DynamoOperationFact::new(
                        DynamoLanguage::Rust,
                        self.rel_path.to_owned(),
                        line,
                        op,
                    );
                    let built = self.build_chain_fact(base, &chain);
                    self.local_builders.insert(name, built);
                    return;
                }
            }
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
