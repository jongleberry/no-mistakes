use super::prove::origin_base as peel;
use super::scope::Handle;
use super::Flow;
use syn::visit::Visit;
use syn::{
    Block, Expr, ExprAssign, ExprAsync, ExprAwait, ExprBinary, ExprCall, ExprClosure, ExprForLoop,
    ExprIf, ExprLoop, ExprMatch, ExprReturn, ExprWhile, ImplItemFn, ItemFn, ItemImpl, ItemMod,
    Local, TraitItemFn,
};

impl<'ast> Visit<'ast> for Flow<'_> {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let Some((_, items)) = &module.content else {
            return;
        };
        let nested = self.bindings.nested(items, &self.locals);
        let bindings = std::mem::replace(&mut self.bindings, nested);
        let helpers = std::mem::replace(&mut self.helpers, super::helpers::collect(items));
        let locals = std::mem::take(&mut self.locals);
        syn::visit::visit_item_mod(self, module);
        self.locals = locals;
        self.helpers = helpers;
        self.bindings = bindings;
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.enter(&item.sig, &item.block);
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        self.locals
            .push(crate::prepared::rust_sql::bindings::Bindings::generics(
                &item.generics,
            ));
        syn::visit::visit_item_impl(self, item);
        self.locals.pop();
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.enter(&item.sig, &item.block);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        if let Some(body) = &item.default {
            self.enter(&item.sig, body);
        }
    }

    fn visit_block(&mut self, block: &'ast Block) {
        self.scopes.push(std::collections::BTreeMap::new());
        let dead = self.dead;
        self.dead = false;
        for (index, stmt) in block.stmts.iter().enumerate() {
            if self.dead {
                break;
            }
            if let Some(local) = super::deferred::unused(self, stmt, &block.stmts[index + 1..]) {
                super::control::deferred(self, |flow| syn::visit::visit_local(flow, local));
                self.bind_local(local);
            } else {
                self.visit_stmt(stmt);
            }
        }
        let ended = self.dead;
        self.dead = dead || ended;
        self.scopes.pop();
    }

    fn visit_local(&mut self, local: &'ast Local) {
        syn::visit::visit_local(self, local);
        if !self.dead {
            self.bind_local(local);
        }
    }

    fn visit_expr_await(&mut self, expr: &'ast ExprAwait) {
        if let Expr::Async(future) = peel(&expr.base) {
            return self.run_body(|flow| flow.visit_block(&future.block));
        }
        if let Expr::MethodCall(call) = peel(&expr.base) {
            if matches!(call.method.to_string().as_str(), "commit" | "rollback") {
                if let Some(Handle::Transaction { id, .. }) =
                    super::scope::place_handle(&self.scopes, &call.receiver)
                {
                    super::scope::close_id(&mut self.scopes, id);
                }
            }
        }
        if self.in_fn && !self.dead && !self.probing {
            super::apply::note_await(
                &self.scopes,
                &self.bindings,
                &self.locals,
                &self.helpers,
                &mut self.calls,
                self.function,
                self.depth == 0 && !self.may_exit,
                expr,
            );
        }
        syn::visit::visit_expr_await(self, expr);
    }

    fn visit_expr_return(&mut self, expr: &'ast ExprReturn) {
        syn::visit::visit_expr_return(self, expr);
        if let Some(returns) = &mut self.returns {
            returns.record(&self.scopes);
        }
        self.dead = true;
    }

    fn visit_expr_assign(&mut self, expr: &'ast ExprAssign) {
        syn::visit::visit_expr_assign(self, expr);
        let Expr::Path(path) = &*expr.left else {
            return;
        };
        let Some(name) = path.path.get_ident() else {
            return;
        };
        let handle = self.classified(&expr.right);
        if let Some(source) = super::scope::moved_name(&expr.right) {
            if name != source.as_str() && matches!(handle, Handle::Transaction { .. }) {
                super::scope::close_name(&mut self.scopes, &source);
            }
        }
        super::scope::replace(&mut self.scopes, &name.to_string(), handle);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        super::builder::visit_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Closure(closure) = super::place::peel_paren(&call.func) {
            if closure.asyncness.is_none() {
                for arg in &call.args {
                    self.visit_expr(arg);
                }
                return super::control::invoked(self, closure);
            }
        }
        if self.in_fn && !self.dead && super::deferred::is_drop(self, call) {
            if let Some(body @ (Expr::Closure(_) | Expr::Async(_))) =
                call.args.first().map(super::place::peel_paren)
            {
                return super::control::deferred(self, |flow| flow.visit_expr(body));
            }
            if let Some(arg) = call.args.first().and_then(super::scope::moved_name) {
                if let Some(Handle::Transaction { id, .. }) =
                    super::scope::lookup(&self.scopes, &arg)
                {
                    super::scope::close_id(&mut self.scopes, id);
                }
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        super::control::visit_if(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast ExprLoop) {
        super::loops::repeat(self, |flow| flow.visit_block(&expr.body));
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast ExprForLoop) {
        super::control::visit_for(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast ExprWhile) {
        super::control::visit_while(self, expr);
    }

    fn visit_expr_match(&mut self, expr: &'ast ExprMatch) {
        super::control::visit_match(self, expr);
    }

    fn visit_expr_closure(&mut self, expr: &'ast ExprClosure) {
        super::control::isolate(self, |flow| super::control::invoked(flow, expr));
    }

    fn visit_expr_async(&mut self, expr: &'ast ExprAsync) {
        super::control::isolate(self, |flow| {
            flow.run_body(|flow| flow.visit_block(&expr.block));
        });
    }

    fn visit_expr_reference(&mut self, expr: &'ast syn::ExprReference) {
        syn::visit::visit_expr_reference(self, expr);
        if expr.mutability.is_some() && self.in_fn && !self.dead {
            super::control::mutable_borrow(self, &expr.expr);
        }
    }

    fn visit_expr_macro(&mut self, expr: &'ast syn::ExprMacro) {
        syn::visit::visit_expr_macro(self, expr);
        if !self.in_fn || self.dead || self.probing {
            return;
        }
        let write = expr.mac.path.segments.last().is_some_and(|segment| {
            matches!(segment.ident.to_string().as_str(), "write" | "writeln")
        });
        if !write {
            return;
        }
        // `write!`/`writeln!` borrow their first argument mutably.
        use syn::parse::Parser as _;
        let parsed = syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated
            .parse2(expr.mac.tokens.clone());
        if let Ok(args) = parsed {
            if let Some(first) = args.first() {
                super::control::mutable_borrow(self, first);
            }
        }
    }

    fn visit_expr_binary(&mut self, expr: &'ast ExprBinary) {
        if matches!(expr.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
            self.visit_expr(&expr.left);
            if !self.dead {
                super::control::isolate(self, |flow| flow.visit_expr(&expr.right));
            }
            return;
        }
        syn::visit::visit_expr_binary(self, expr);
        super::control::compound_assign(self, expr);
    }
}
