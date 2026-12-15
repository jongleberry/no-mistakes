mod functions;
mod helpers;
mod methods;

use super::{LoopCall, Scan};
use helpers::{expr_callee, pat_names, unwrap_parens};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, Expr, ImplItemFn, ItemFn, TraitItemFn};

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
        // The synthetic wrapper is module scope, so its functions remain visible.
        syn::visit::visit_block(&mut visitor, &block);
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
    bindings: Vec<String>,
    module_depth: usize,
    function_values: std::collections::HashSet<String>,
}

impl RustVisitor {
    fn record_call(&mut self, callee: &str, line: u32) {
        self.record_invocation(callee, line, false);
    }

    fn record_invocation(&mut self, callee: &str, line: u32, awaited: bool) {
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
                shadowed: self
                    .bindings
                    .iter()
                    .any(|name| name == "*" || name == callee),
                awaited,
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
        let bindings = self.shadow_stack.last().unwrap_or(&self.module_bindings);
        self.scoped(bindings.clone(), body);
        self.fn_stack = saved_fns;
        self.loop_stack = saved_loops;
    }
}

impl<'ast> Visit<'ast> for RustVisitor {
    fn visit_block(&mut self, block: &'ast Block) {
        self.scoped(helpers::local_bindings(block), |this| {
            syn::visit::visit_block(this, block)
        });
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        syn::visit::visit_local(self, local);
        self.bindings.extend(pat_names(&local.pat));
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(pat_names(&arm.pat), |this| syn::visit::visit_arm(this, arm));
    }

    fn visit_expr_let(&mut self, expr: &'ast syn::ExprLet) {
        self.visit_expr(&expr.expr);
        self.bindings.extend(pat_names(&expr.pat));
    }

    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        self.scoped(Vec::new(), |this| {
            this.visit_expr(&node.cond);
            this.visit_block(&node.then_branch);
        });
        if let Some((_, branch)) = &node.else_branch {
            self.visit_expr(branch);
        }
    }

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
        self.scoped(pat_names(&node.pat), |this| this.visit_block(&node.body));
        self.loop_stack.pop();
    }

    fn visit_expr_while(&mut self, node: &'ast syn::ExprWhile) {
        self.loop_stack.push("while");
        self.scoped(Vec::new(), |this| syn::visit::visit_expr_while(this, node));
        self.loop_stack.pop();
    }

    fn visit_expr_loop(&mut self, node: &'ast syn::ExprLoop) {
        self.loop_stack.push("loop");
        self.visit_block(&node.body);
        self.loop_stack.pop();
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.visit_deferred(|this| this.visit_closure_body(node));
    }

    fn visit_expr_async(&mut self, node: &'ast syn::ExprAsync) {
        self.visit_deferred(|this| this.visit_block(&node.block));
    }

    fn visit_expr_await(&mut self, node: &'ast syn::ExprAwait) {
        if let Expr::Async(async_block) = unwrap_parens(&node.base) {
            self.visit_block(&async_block.block);
        } else if let Expr::Call(call) = unwrap_parens(&node.base) {
            self.visit_call(call, true);
        } else {
            if !matches!(unwrap_parens(&node.base), Expr::MethodCall(_)) {
                self.record_call("<await>", node.await_token.span.start().line as u32);
            }
            self.visit_expr(&node.base);
        }
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        self.visit_call(node, false);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        self.visit_method_call(node);
    }
}
