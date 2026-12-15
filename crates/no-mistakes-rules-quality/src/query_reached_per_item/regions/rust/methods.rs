use super::{expr_callee, helpers, unwrap_parens, Expr, RustVisitor};
use syn::{spanned::Spanned, visit::Visit};

impl RustVisitor {
    pub(super) fn visit_await(&mut self, node: &syn::ExprAwait) {
        let base = unwrap_parens(&node.base);
        match helpers::await_operand(base) {
            Expr::Async(async_block) => self.visit_block(&async_block.block),
            Expr::Call(call)
                if matches!(base, Expr::Call(_)) || self.calls_async_function(call) =>
            {
                self.visit_call(call, true);
            }
            _ => {
                if !matches!(base, Expr::MethodCall(_)) {
                    self.record_call("<await>", node.await_token.span.start().line as u32);
                }
                self.visit_expr(&node.base);
            }
        }
    }

    fn calls_async_function(&self, call: &syn::ExprCall) -> bool {
        // A synchronous call can construct a future whose body is deferred.
        expr_callee(&call.func).is_some_and(|callee| self.scan.async_functions.contains(&callee))
    }

    pub(super) fn scoped(&mut self, names: Vec<String>, body: impl FnOnce(&mut Self)) {
        let start = self.bindings.len();
        self.bindings.extend(names);
        body(self);
        self.bindings.truncate(start);
    }

    pub(super) fn visit_call(&mut self, node: &syn::ExprCall, awaited: bool) {
        let line = node.func.span().start().line as u32;
        if let Some(callee) = expr_callee(&node.func) {
            self.record_invocation(&callee, line, awaited);
        } else {
            self.visit_expr(&node.func);
            self.record_call("<expr>", line);
        }
        for arg in &node.args {
            self.visit_unmodeled_argument(arg);
        }
    }

    pub(super) fn visit_closure_body(&mut self, closure: &syn::ExprClosure) {
        let names = closure.inputs.iter().flat_map(super::pat_names).collect();
        self.scoped(names, |this| this.visit_expr(&closure.body));
    }

    pub(super) fn visit_unmodeled_argument(&mut self, arg: &Expr) {
        let value = unwrap_parens(arg);
        if matches!(value, Expr::Closure(_))
            || expr_callee(value).is_some_and(|name| self.function_values.contains(&name))
        {
            self.loop_stack.push("each");
            self.record_call("<callback>", arg.span().start().line as u32);
            self.loop_stack.pop();
        }
        self.visit_expr(arg);
    }

    pub(super) fn visit_method_call(&mut self, node: &syn::ExprMethodCall) {
        let method = node.method.to_string();
        let line = node.method.span().start().line as u32;
        if let Some(base) = expr_callee(&node.receiver) {
            self.record_call(&format!("{base}.{method}"), line);
        } else {
            self.visit_expr(&node.receiver);
            self.record_call(&format!("<expr>.{method}"), line);
        }
        let callback = super::super::iterators::rust_callback(&method).filter(|_| {
            !matches!(method.as_str(), "map" | "filter" | "inspect")
                || collection_receiver(&node.receiver)
        });
        for (index, arg) in node.args.iter().enumerate() {
            if callback != Some(index) {
                if callback.is_some() {
                    self.visit_expr(arg);
                } else {
                    self.visit_unmodeled_argument(arg);
                }
                continue;
            }
            let closure = match unwrap_parens(arg) {
                Expr::Closure(closure) => Some(closure),
                _ => {
                    self.visit_expr(arg);
                    None
                }
            };
            self.loop_stack.push("each");
            if let Some(closure) = closure {
                self.visit_closure_body(closure);
            } else {
                self.record_call("<callback>", arg.span().start().line as u32);
            }
            self.loop_stack.pop();
        }
    }
}

fn collection_receiver(receiver: &Expr) -> bool {
    match unwrap_parens(receiver) {
        Expr::Range(_) => true,
        Expr::MethodCall(call) => {
            matches!(
                call.method.to_string().as_str(),
                "iter"
                    | "iter_mut"
                    | "into_iter"
                    | "chars"
                    | "char_indices"
                    | "bytes"
                    | "lines"
                    | "split_whitespace"
                    | "windows"
                    | "chunks"
                    | "drain"
                    | "keys"
                    | "values"
                    | "values_mut"
            ) || collection_receiver(&call.receiver)
        }
        _ => false,
    }
}
