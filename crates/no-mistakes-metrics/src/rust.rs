//! Per-function McCabe cyclomatic complexity walk over a `syn` Rust AST.

use crate::model::{disambiguate_duplicate_names, FunctionComplexity};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, BinOp, ExprBinary, ExprClosure, ExprForLoop, ExprIf, ExprLoop, ExprTry, ExprWhile, File,
    ImplItemFn, ItemFn, ItemImpl, ItemMod, ItemTrait, LocalInit, Pat, TraitItemFn, Type,
};

struct Frame {
    name: String,
    start_line: u32,
    end_line: u32,
    complexity: u32,
}

struct RustComplexityCollector<'s> {
    file: &'s str,
    scope_stack: Vec<String>,
    stack: Vec<Frame>,
    finished: Vec<FunctionComplexity>,
}

impl RustComplexityCollector<'_> {
    fn bump(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            top.complexity = top.complexity.saturating_add(1);
        }
    }

    fn scoped_name(&self, local: &str) -> String {
        if self.scope_stack.is_empty() {
            local.to_string()
        } else {
            format!("{}::{local}", self.scope_stack.join("::"))
        }
    }

    fn enter_span(&mut self, name: String, span: proc_macro2::Span) {
        self.stack.push(Frame {
            name,
            start_line: span.start().line as u32,
            end_line: span.end().line as u32,
            complexity: 1,
        });
    }

    fn enter_fn_block(&mut self, local: String, span: proc_macro2::Span, block: &syn::Block) {
        let name = self.scoped_name(&local);
        self.enter_span(name, span);
        self.scope_stack.push(local);
        visit::visit_block(self, block);
        self.scope_stack.pop();
        self.exit();
    }

    fn exit(&mut self) {
        if let Some(frame) = self.stack.pop() {
            self.finished.push(FunctionComplexity {
                file: self.file.to_string(),
                name: frame.name,
                start_line: frame.start_line,
                end_line: frame.end_line,
                complexity: frame.complexity,
            });
        }
    }
}

fn impl_type_name(ty: &Type) -> String {
    match ty {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map_or_else(|| "impl".into(), |s| s.ident.to_string()),
        Type::Reference(r) => impl_type_name(&r.elem),
        _ => "impl".to_string(),
    }
}

impl<'ast> Visit<'ast> for RustComplexityCollector<'_> {
    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if item.content.is_some() {
            self.scope_stack.push(item.ident.to_string());
            visit::visit_item_mod(self, item);
            self.scope_stack.pop();
        }
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        self.scope_stack.push(impl_type_name(&item.self_ty));
        visit::visit_item_impl(self, item);
        self.scope_stack.pop();
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        self.scope_stack.push(item.ident.to_string());
        visit::visit_item_trait(self, item);
        self.scope_stack.pop();
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.enter_fn_block(item.sig.ident.to_string(), item.span(), &item.block);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.enter_fn_block(item.sig.ident.to_string(), item.span(), &item.block);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        if let Some(block) = item.default.as_ref() {
            self.enter_fn_block(item.sig.ident.to_string(), item.span(), block);
        }
    }

    fn visit_expr_closure(&mut self, expr: &'ast ExprClosure) {
        let span = expr.span();
        let name = format!("closure@{}", span.start().line);
        self.enter_span(name, span);
        visit::visit_expr(self, &expr.body);
        self.exit();
    }

    fn visit_local_init(&mut self, init: &'ast LocalInit) {
        if init.diverge.is_some() {
            self.bump();
        }
        visit::visit_local_init(self, init);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        self.bump();
        visit::visit_expr_if(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast ExprWhile) {
        self.bump();
        visit::visit_expr_while(self, expr);
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast ExprForLoop) {
        self.bump();
        visit::visit_expr_for_loop(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast ExprLoop) {
        self.bump();
        visit::visit_expr_loop(self, expr);
    }

    fn visit_arm(&mut self, arm: &'ast Arm) {
        match &arm.pat {
            Pat::Wild(_) => {}
            Pat::Guard(g) => {
                if !matches!(g.pat.as_ref(), Pat::Wild(_)) {
                    self.bump();
                }
                self.bump();
            }
            _ => self.bump(),
        }
        visit::visit_arm(self, arm);
    }

    fn visit_expr_try(&mut self, expr: &'ast ExprTry) {
        self.bump();
        visit::visit_expr_try(self, expr);
    }

    fn visit_expr_binary(&mut self, expr: &'ast ExprBinary) {
        if matches!(expr.op, BinOp::And(_) | BinOp::Or(_)) {
            self.bump();
        }
        visit::visit_expr_binary(self, expr);
    }
}

/// Parses Rust source with `syn` and collects per-function cyclomatic complexity.
pub fn collect_rust_complexity(source: &str, file: &str) -> syn::Result<Vec<FunctionComplexity>> {
    let ast = syn::parse_file(source)?;
    Ok(collect_rust_complexity_from_file(&ast, file))
}

/// Collects per-function cyclomatic complexity from an already-parsed `syn::File`.
pub fn collect_rust_complexity_from_file(ast: &File, file: &str) -> Vec<FunctionComplexity> {
    let mut collector = RustComplexityCollector {
        file,
        scope_stack: Vec::new(),
        stack: Vec::new(),
        finished: Vec::new(),
    };
    collector.visit_file(ast);
    collector.finished.sort_by(|a, b| {
        (a.start_line, a.end_line, &a.name).cmp(&(b.start_line, b.end_line, &b.name))
    });
    disambiguate_duplicate_names(&mut collector.finished);
    collector.finished
}
