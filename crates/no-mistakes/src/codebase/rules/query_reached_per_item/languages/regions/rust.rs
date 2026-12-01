mod functions;
mod helpers;
mod methods;

use super::{LoopCall, Scan};
use helpers::{expr_callee, pat_names, unwrap_parens};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, Expr, ImplItemFn, ItemFn, Pat, TraitItemFn};

pub(super) fn scan(source: &str) -> Scan {
    let mut visitor = RustVisitor::default();
    if let Ok(file) = syn::parse_file(source) {
        for item in &file.items {
            if let syn::Item::Use(import) = item {
                helpers::use_bindings(&import.tree, &mut visitor.module_bindings);
            }
        }
        visitor.function_values = helpers::function_values(&file);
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
    module_bindings: Vec<String>,
    module_depth: usize,
    function_values: std::collections::HashSet<String>,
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
                shadowed: false,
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
        self.scan
            .shadows
            .iter_mut()
            .rev()
            .find(|(name, _)| name == function)
            .into_iter()
            .for_each(|(_, row)| row.extend(names.iter().cloned()));
    }
}

impl<'ast> Visit<'ast> for RustVisitor {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        self.visit_named_function(node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        self.visit_associated_function(&node.sig, &node.block);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) {
        if let Some(block) = &node.default {
            self.visit_associated_function(&node.sig, block);
        }
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        self.module_depth += 1;
        syn::visit::visit_item_mod(self, node);
        self.module_depth -= 1;
    }

    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        if node.ident.is_none() {
            self.visit_macro(&node.mac);
        }
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for name in node.path.segments.last().into_iter() {
            self.record_call(
                &format!("<macro>.{}", name.ident),
                node.path.span().start().line as u32,
            );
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
            self.visit_unmodeled_argument(arg);
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        self.visit_method_call(node);
    }
}
