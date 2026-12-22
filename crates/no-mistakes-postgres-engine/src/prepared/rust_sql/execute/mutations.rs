use std::collections::BTreeSet;
use syn::visit::Visit;
use syn::{Expr, ExprClosure, ImplItemFn, Item, PatIdent, TraitItemFn};

use super::targets::Targets;

pub(super) fn bindings(pattern: &syn::Pat) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    Bindings(&mut names).visit_pat(pattern);
    names
}

#[derive(Default)]
pub(super) struct Names(BTreeSet<String>);
struct Bindings<'a>(&'a mut BTreeSet<String>);
impl Visit<'_> for Bindings<'_> {
    fn visit_pat_ident(&mut self, pattern: &PatIdent) {
        self.0.insert(pattern.ident.to_string());
        syn::visit::visit_pat_ident(self, pattern);
    }
}

#[derive(Default)]
struct MutableBorrow(bool);

impl Visit<'_> for MutableBorrow {
    fn visit_pat_ident(&mut self, pat: &PatIdent) {
        self.0 |= pat.by_ref.is_some() && pat.mutability.is_some();
        syn::visit::visit_pat_ident(self, pat);
    }
}

impl Names {
    // A ref mut pattern borrows the source place before its names enter scope.
    fn pattern_source(&mut self, pat: &syn::Pat, source: &Expr) {
        let mut borrow = MutableBorrow::default();
        borrow.visit_pat(pat);
        if borrow.0 {
            self.borrow_place(source);
        }
    }
}

impl Names {
    // A constructor, tuple or other value expression creates a temporary.
    fn borrow_place(&mut self, source: &Expr) {
        match super::place::peel_paren(source) {
            Expr::Path(path) => Targets(&mut self.0).visit_expr_path(path),
            Expr::Index(index) => self.borrow_place(&index.expr),
            Expr::Field(field) => self.borrow_place(&field.base),
            Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Deref(_)) => {
                // A computed reference can still point into its receiver.
                Targets(&mut self.0).visit_expr(&unary.expr);
            }
            _ => {}
        }
    }

    fn condition(&mut self, expr: &Expr, shadowed: &mut BTreeSet<String>) {
        let expr = super::place::peel_paren(expr);
        if let Expr::Binary(binary) = expr {
            if matches!(binary.op, syn::BinOp::And(_)) {
                self.condition(&binary.left, shadowed);
                self.condition(&binary.right, shadowed);
                return;
            }
        }
        let mut local = Self::default();
        local.visit_expr(expr);
        self.0.extend(local.0.difference(shadowed).cloned());
        if let Expr::Let(binding) = expr {
            Bindings(shadowed).visit_pat(&binding.pat);
        }
    }

    fn body(&mut self, block: &syn::Block, shadowed: &BTreeSet<String>) {
        let mut local = Self::default();
        local.visit_block(block);
        self.0.extend(local.0.difference(shadowed).cloned());
    }
}

impl Visit<'_> for Names {
    fn visit_expr_if(&mut self, expr: &syn::ExprIf) {
        let mut shadowed = BTreeSet::new();
        self.condition(&expr.cond, &mut shadowed);
        self.body(&expr.then_branch, &shadowed);
        if let Some((_, other)) = &expr.else_branch {
            self.visit_expr(other);
        }
    }

    fn visit_expr_while(&mut self, expr: &syn::ExprWhile) {
        let mut shadowed = BTreeSet::new();
        self.condition(&expr.cond, &mut shadowed);
        self.body(&expr.body, &shadowed);
    }

    fn visit_expr_for_loop(&mut self, expr: &syn::ExprForLoop) {
        self.visit_expr(&expr.expr);
        let mut shadowed = BTreeSet::new();
        Bindings(&mut shadowed).visit_pat(&expr.pat);
        self.body(&expr.body, &shadowed);
    }

    fn visit_expr_match(&mut self, expr: &syn::ExprMatch) {
        for arm in &expr.arms {
            self.pattern_source(&arm.pat, &expr.expr);
        }
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_local(&mut self, binding: &syn::Local) {
        if let Some(init) = &binding.init {
            self.pattern_source(&binding.pat, &init.expr);
        }
        syn::visit::visit_local(self, binding);
    }

    fn visit_expr_let(&mut self, expr: &syn::ExprLet) {
        self.pattern_source(&expr.pat, &expr.expr);
        syn::visit::visit_expr_let(self, expr);
    }

    fn visit_arm(&mut self, arm: &syn::Arm) {
        let mut local = Self::default();
        syn::visit::visit_arm(&mut local, arm);
        let shadowed = bindings(&arm.pat);
        self.0.extend(local.0.difference(&shadowed).cloned());
    }

    fn visit_block(&mut self, block: &syn::Block) {
        let mut shadowed = BTreeSet::new();
        for stmt in &block.stmts {
            let mut local = Self::default();
            local.visit_stmt(stmt);
            self.0.extend(local.0.difference(&shadowed).cloned());
            if let syn::Stmt::Local(binding) = stmt {
                Bindings(&mut shadowed).visit_pat(&binding.pat);
            }
        }
    }

    fn visit_expr(&mut self, expr: &Expr) {
        let target = match expr {
            Expr::MethodCall(call) if call.method == "as_mut" && call.args.is_empty() => {
                self.borrow_place(&call.receiver);
                None
            }
            Expr::Assign(assign) => Some(&assign.left),
            Expr::Binary(binary) if super::compound::is_compound(&binary.op) => Some(&binary.left),
            Expr::Reference(reference) if reference.mutability.is_some() => {
                self.borrow_place(&reference.expr);
                None
            }
            _ => None,
        };
        if let Some(place) = target {
            Targets(&mut self.0).visit_expr(place);
        }
        syn::visit::visit_expr(self, expr);
    }
    fn visit_item(&mut self, _: &Item) {}
    fn visit_impl_item_fn(&mut self, _: &ImplItemFn) {}
    fn visit_trait_item_fn(&mut self, _: &TraitItemFn) {}
    fn visit_expr_call(&mut self, call: &syn::ExprCall) {
        syn::visit::visit_expr_call(self, call);
        if let Expr::Closure(closure) = super::place::peel_paren(&call.func) {
            if closure.asyncness.is_none() && closure.capture.is_none() {
                let shadowed = closure.inputs.iter().flat_map(bindings).collect();
                let mut local = Self::default();
                local.visit_expr(&closure.body);
                self.0.extend(local.0.difference(&shadowed).cloned());
            }
        }
    }
    fn visit_expr_closure(&mut self, _: &ExprClosure) {}
}

impl Names {
    pub(super) fn preceding_expr(&mut self, expr: &syn::Expr) {
        self.visit_expr(expr);
    }

    pub(super) fn preceding(&mut self, statement: &syn::Stmt) {
        self.visit_stmt(statement);
        if let syn::Stmt::Local(binding) = statement {
            Bindings(&mut self.0).visit_pat(&binding.pat);
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &String> {
        self.0.iter()
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub(super) fn affects(&self, expr: &Expr) -> bool {
        match super::place::peel_place(expr) {
            super::place::Place::Name(name) => self.contains(&name.to_string()),
            super::place::Place::Reborrow(inner) => self.affects(inner),
            super::place::Place::Other => false,
        }
    }
}
