use super::{LoopCall, Scan};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, FnArg, ImplItemFn, ItemFn, PatIdent, TraitItemFn};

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

    fn visit_fn<'ast>(
        &mut self,
        name: String,
        inputs: &'ast syn::punctuated::Punctuated<FnArg, syn::token::Comma>,
        block: &'ast Block,
    ) {
        let mut pat_names = PatNames::default();
        for arg in inputs {
            if let FnArg::Typed(pat_type) = arg {
                pat_names.visit_pat(&pat_type.pat);
            }
        }
        let mut shadows = pat_names.names;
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
        let saved_loops = std::mem::take(&mut self.loop_stack);
        let saved_fns = std::mem::take(&mut self.fn_stack);
        self.visit_expr(&node.body);
        self.fn_stack = saved_fns;
        self.loop_stack = saved_loops;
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
        if matches!(method.as_str(), "for_each" | "try_for_each") && node.args.len() == 1 {
            if let Expr::Closure(closure) = unwrap_parens(&node.args[0]) {
                self.visit_expr(&node.receiver);
                self.loop_stack.push("each");
                self.visit_expr(&closure.body);
                self.loop_stack.pop();
                return;
            }
        }
        let line = node.method.span().start().line as u32;
        if let Some(base) = expr_callee(&node.receiver) {
            self.record_call(&format!("{base}.{method}"), line);
        } else {
            self.visit_expr(&node.receiver);
            self.record_call(&format!("<expr>.{method}"), line);
        }
        for arg in &node.args {
            self.visit_expr(arg);
        }
    }
}

#[derive(Default)]
struct PatNames {
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for PatNames {
    fn visit_pat_ident(&mut self, node: &'ast PatIdent) {
        self.names.push(node.ident.to_string());
        visit::visit_pat_ident(self, node);
    }
}

fn unwrap_parens(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(inner) = expr {
        expr = &inner.expr;
    }
    expr
}

fn expr_callee(expr: &Expr) -> Option<String> {
    match unwrap_parens(expr) {
        Expr::Path(path) => Some(
            path.path
                .segments
                .iter()
                .map(|seg| seg.ident.to_string())
                .collect::<Vec<_>>()
                .join("::"),
        ),
        Expr::Field(field) => match &field.member {
            syn::Member::Named(ident) => Some(format!("{}.{ident}", expr_callee(&field.base)?)),
            syn::Member::Unnamed(_) => None,
        },
        _ => None,
    }
}
