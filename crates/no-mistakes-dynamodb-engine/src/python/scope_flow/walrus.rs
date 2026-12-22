use super::{as_comprehension, classify_expr, hide_target, visit_defaults, ExprKind, ScopeBinding};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Comprehension, Expr};
use std::collections::{BTreeMap, HashSet};

pub fn collect_target_names(target: &Expr, out: &mut HashSet<String>) {
    match target {
        Expr::Name(n) => {
            out.insert(n.id.to_string());
        }
        Expr::Tuple(t) => t.elts.iter().for_each(|e| collect_target_names(e, out)),
        Expr::List(l) => l.elts.iter().for_each(|e| collect_target_names(e, out)),
        Expr::Starred(s) => collect_target_names(&s.value, out),
        _ => {}
    }
}

pub fn apply_walrus<B: ScopeBinding>(
    expr: &Expr,
    scope: &mut BTreeMap<String, B>,
    conditional: bool,
    resolve: impl Fn(&Expr, &BTreeMap<String, B>) -> Option<B> + Copy,
) {
    WalrusWalker {
        scope,
        conditional,
        resolve,
    }
    .visit_expr(expr);
}

pub fn collect_walrus(expr: &Expr, out: &mut HashSet<String>) {
    struct Collector<'a>(&'a mut HashSet<String>);
    impl<'ast> Visitor<'ast> for Collector<'_> {
        fn visit_expr(&mut self, expr: &'ast Expr) {
            if let Expr::Named(n) = expr {
                self.visit_expr(&n.value);
                collect_target_names(&n.target, self.0);
                return;
            }
            if let Expr::Lambda(l) = expr {
                if let Some(params) = &l.parameters {
                    params
                        .iter_non_variadic_params()
                        .filter_map(|p| p.default.as_deref())
                        .for_each(|d| self.visit_expr(d));
                }
                return;
            }
            visitor::walk_expr(self, expr);
        }
    }
    Collector(out).visit_expr(expr);
}

struct WalrusWalker<'a, B, F> {
    scope: &'a mut BTreeMap<String, B>,
    conditional: bool,
    resolve: F,
}

impl<'ast, B: ScopeBinding, F: Fn(&Expr, &BTreeMap<String, B>) -> Option<B> + Copy> Visitor<'ast>
    for WalrusWalker<'_, B, F>
{
    fn visit_expr(&mut self, expr: &'ast Expr) {
        match classify_expr(expr) {
            ExprKind::Named => {
                if let Expr::Named(n) = expr {
                    self.visit_expr(&n.value);
                    let rhs = (self.resolve)(&n.value, self.scope);
                    if self.conditional {
                        mark_target_uncertain(&n.target, rhs, self.scope);
                    } else if let (Expr::Name(name), Some(binding)) = (n.target.as_ref(), rhs) {
                        self.scope.insert(name.id.to_string(), binding);
                    } else {
                        hide_target(&n.target, self.scope);
                    }
                }
            }
            ExprKind::BoolOp => {
                if let Expr::BoolOp(b) = expr {
                    self.visit_slice(&b.values);
                }
            }
            ExprKind::If => {
                if let Expr::If(i) = expr {
                    self.visit_expr(&i.test);
                    let prev = self.conditional;
                    self.conditional = true;
                    self.visit_expr(&i.body);
                    self.visit_expr(&i.orelse);
                    self.conditional = prev;
                }
            }
            ExprKind::Comprehension => {
                if let Some((gens, key, value)) = as_comprehension(expr) {
                    self.visit_comp(gens, key.into_iter().chain([value]));
                }
            }
            ExprKind::Lambda => {
                // Deliberately skip `l.body`: walrus inside a lambda binds locally to the lambda.
                if let Expr::Lambda(l) = expr {
                    visit_defaults(l.parameters.as_deref(), |d| self.visit_expr(d));
                }
            }
            ExprKind::Call | ExprKind::Container => visitor::walk_expr(self, expr),
            ExprKind::Name | ExprKind::Leaf => {}
        }
    }
}

impl<B: ScopeBinding, F: Fn(&Expr, &BTreeMap<String, B>) -> Option<B> + Copy>
    WalrusWalker<'_, B, F>
{
    fn visit_slice(&mut self, values: &[Expr]) {
        if let Some((first, rest)) = values.split_first() {
            self.visit_expr(first);
            let prev = self.conditional;
            self.conditional = true;
            for expr in rest {
                self.visit_expr(expr);
            }
            self.conditional = prev;
        }
    }

    fn visit_comp<'a>(
        &mut self,
        generators: &'a [Comprehension],
        elts: impl IntoIterator<Item = &'a Expr>,
    ) {
        let prev = self.conditional;
        for (idx, gen) in generators.iter().enumerate() {
            if idx > 0 {
                self.conditional = true;
            }
            self.visit_expr(&gen.iter);
            self.conditional = true;
            for cond in &gen.ifs {
                self.visit_expr(cond);
            }
        }
        self.conditional = true;
        for elt in elts {
            self.visit_expr(elt);
        }
        self.conditional = prev;
    }
}

fn mark_target_uncertain<B: ScopeBinding>(
    target: &Expr,
    rhs: Option<B>,
    scope: &mut BTreeMap<String, B>,
) {
    // Python grammar restricts walrus (`:=`) targets to simple names.
    if let Expr::Name(name) = target {
        let old = scope.get(name.id.as_str());
        if let (Some(a), Some(b)) = (old, rhs.as_ref()) {
            if let Some(definite) = a.merge_definite(b) {
                scope.insert(name.id.to_string(), definite);
                return;
            }
        }
        if let Some(combined) = [old, rhs.as_ref()]
            .into_iter()
            .flatten()
            .map(ScopeBinding::to_uncertain)
            .reduce(ScopeBinding::combine_uncertain)
        {
            scope.insert(name.id.to_string(), combined);
        }
    }
}
