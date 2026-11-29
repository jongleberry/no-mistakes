mod helpers;

use super::{LoopCall, Scan};
use helpers::{expr_callee, pat_names, unwrap_parens};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, Expr, FnArg, ImplItemFn, ItemFn, Pat, TraitItemFn};

pub(super) fn scan(source: &str) -> Scan {
    let mut visitor = RustVisitor::default();
    if let Ok(file) = syn::parse_file(source) {
        visitor.visit_file(&file);
        return visitor.scan;
    }
    if let Ok(block) = syn::parse_str::<Block>(&format!("{{{source}}}")) {
        visitor.visit_block(&block);
        return visitor.scan;
    }
    Scan {
        unparseable: true,
        ..Scan::default()
    }
}

#[derive(Default)]
struct RustVisitor {
    scan: Scan,
    fn_stack: Vec<String>,
    shadow_stack: Vec<Vec<String>>,
    loop_stack: Vec<&'static str>,
}

impl RustVisitor {
    fn record_call(&mut self, callee: &str, line: u32) {
        if let Some(function) = self.fn_stack.last() {
            self.scan
                .body_calls
                .push((function.clone(), callee.to_string()));
        }
        if let Some(construct) = self.loop_stack.last() {
            self.scan.loops.push(LoopCall {
                line,
                callee: callee.to_string(),
                construct,
                function: self
                    .fn_stack
                    .last()
                    .cloned()
                    .unwrap_or_else(|| "<module>".to_string()),
            });
        }
    }

    fn visit_deferred(&mut self, body: impl FnOnce(&mut Self)) {
        let saved_loops = std::mem::take(&mut self.loop_stack);
        let saved_fns = std::mem::take(&mut self.fn_stack);
        body(self);
        self.fn_stack = saved_fns;
        self.loop_stack = saved_loops;
    }

    fn record_closure_shadows(
        &mut self,
        inputs: &syn::punctuated::Punctuated<Pat, syn::token::Comma>,
    ) {
        let Some(function) = self.fn_stack.last() else {
            return;
        };
        let names: Vec<String> = inputs.iter().flat_map(pat_names).collect();
        if let Some((_, row)) = self
            .scan
            .shadows
            .iter_mut()
            .rev()
            .find(|(name, _)| name == function)
        {
            row.extend(names);
        }
    }

    fn visit_fn<'ast>(
        &mut self,
        name: String,
        inputs: &'ast syn::punctuated::Punctuated<FnArg, syn::token::Comma>,
        block: &'ast Block,
    ) {
        let mut shadows: Vec<String> = inputs
            .iter()
            .filter_map(|arg| match arg {
                FnArg::Typed(pat_type) => Some(pat_names(&pat_type.pat)),
                FnArg::Receiver(_) => None,
            })
            .flatten()
            .collect();
        if let Some(outer) = self.shadow_stack.last() {
            shadows.extend(outer.iter().cloned());
        }
        self.scan.functions.push(name.clone());
        self.scan.shadows.push((name.clone(), shadows.clone()));
        let saved = std::mem::take(&mut self.loop_stack);
        self.fn_stack.push(name);
        self.shadow_stack.push(shadows);
        self.visit_block(block);
        self.shadow_stack.pop();
        self.fn_stack.pop();
        self.loop_stack = saved;
    }
}

impl<'ast> Visit<'ast> for RustVisitor {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        self.visit_fn(node.sig.ident.to_string(), &node.sig.inputs, &node.block);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        self.visit_fn(node.sig.ident.to_string(), &node.sig.inputs, &node.block);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) {
        if let Some(block) = &node.default {
            self.visit_fn(node.sig.ident.to_string(), &node.sig.inputs, block);
        }
    }

    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.visit_expr(&node.expr);
        self.loop_stack.push("for");
        self.visit_block(&node.body);
        self.loop_stack.pop();
    }

    fn visit_expr_while(&mut self, node: &'ast syn::ExprWhile) {
        self.loop_stack.push("while");
        self.visit_expr(&node.cond);
        self.visit_block(&node.body);
        self.loop_stack.pop();
    }

    fn visit_expr_loop(&mut self, node: &'ast syn::ExprLoop) {
        self.loop_stack.push("loop");
        self.visit_block(&node.body);
        self.loop_stack.pop();
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.visit_deferred(|this| this.visit_expr(&node.body));
    }

    fn visit_expr_async(&mut self, node: &'ast syn::ExprAsync) {
        self.visit_deferred(|this| this.visit_block(&node.block));
    }

    fn visit_expr_await(&mut self, node: &'ast syn::ExprAwait) {
        if let Expr::Async(async_block) = unwrap_parens(&node.base) {
            self.visit_block(&async_block.block);
        } else {
            self.visit_expr(&node.base);
        }
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        let line = node.func.span().start().line as u32;
        if let Some(callee) = expr_callee(&node.func) {
            self.record_call(&callee, line);
        } else {
            self.visit_expr(&node.func);
            self.record_call("<expr>", line);
        }
        for arg in &node.args {
            self.visit_expr(arg);
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        let method = node.method.to_string();
        let line = node.method.span().start().line as u32;
        if let Some(base) = expr_callee(&node.receiver) {
            self.record_call(&format!("{base}.{method}"), line);
        } else {
            self.visit_expr(&node.receiver);
            self.record_call(&format!("<expr>.{method}"), line);
        }
        if matches!(method.as_str(), "for_each" | "try_for_each") && node.args.len() == 1 {
            if let Expr::Closure(closure) = unwrap_parens(&node.args[0]) {
                self.record_closure_shadows(&closure.inputs);
                self.loop_stack.push("each");
                self.visit_expr(&closure.body);
                self.loop_stack.pop();
                return;
            }
        }
        for arg in &node.args {
            self.visit_expr(arg);
        }
    }
}
