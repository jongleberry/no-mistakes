use super::{as_comprehension, hide_target, visit_defaults, ScopeBinding};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::Expr;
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
    evaluate(expr, scope, conditional, resolve, |_, _| {});
}

type Scope<B> = BTreeMap<String, B>;

pub fn evaluate<B: ScopeBinding>(
    expr: &Expr,
    scope: &mut Scope<B>,
    conditional: bool,
    resolve: impl Fn(&Expr, &Scope<B>) -> Option<B> + Copy,
    mut inspect: impl FnMut(&Expr, &Scope<B>),
) {
    let before = conditional.then(|| scope.clone());
    WalrusWalker {
        scope,
        resolve,
        inspect: &mut inspect,
    }
    .visit_expr(expr);
    if let Some(before) = before {
        *scope = super::merge_scopes(&[before, std::mem::take(scope)]);
    }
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

struct WalrusWalker<'a, B, F, I> {
    scope: &'a mut Scope<B>,
    resolve: F,
    inspect: &'a mut I,
}

impl<
        'ast,
        B: ScopeBinding,
        F: Fn(&Expr, &Scope<B>) -> Option<B> + Copy,
        I: FnMut(&Expr, &Scope<B>),
    > Visitor<'ast> for WalrusWalker<'_, B, F, I>
{
    fn visit_expr(&mut self, expr: &'ast Expr) {
        (self.inspect)(expr, self.scope);
        match expr {
            Expr::Named(n) => {
                self.visit_expr(&n.value);
                if let (Expr::Name(name), Some(binding)) =
                    (n.target.as_ref(), (self.resolve)(&n.value, self.scope))
                {
                    self.scope.insert(name.id.to_string(), binding);
                } else {
                    hide_target(&n.target, self.scope);
                }
            }
            Expr::BoolOp(b) => {
                let mut skipped = None;
                for (index, value) in b.values.iter().enumerate() {
                    if index > 0 {
                        super::merge_into(&mut skipped, self.scope);
                    }
                    self.visit_expr(value);
                }
                if let Some(path) = skipped {
                    *self.scope = super::merge_scopes(&[path, std::mem::take(self.scope)]);
                }
            }
            Expr::If(i) => {
                self.visit_expr(&i.test);
                let before = self.scope.clone();
                self.visit_expr(&i.body);
                let then = std::mem::replace(self.scope, before);
                self.visit_expr(&i.orelse);
                *self.scope = super::merge_scopes(&[then, std::mem::take(self.scope)]);
            }
            Expr::Lambda(l) => {
                visit_defaults(l.parameters.as_deref(), |d| {
                    apply_walrus(d, self.scope, false, self.resolve);
                });
            }
            _ => {
                // Each engine inspects comprehension calls in its own iteration scope.
                if let Some((gens, key, value)) = as_comprehension(expr) {
                    for (idx, gen) in gens.iter().enumerate() {
                        apply_walrus(&gen.iter, self.scope, idx > 0, self.resolve);
                        for cond in &gen.ifs {
                            apply_walrus(cond, self.scope, true, self.resolve);
                        }
                    }
                    for elt in key.into_iter().chain([value]) {
                        apply_walrus(elt, self.scope, true, self.resolve);
                    }
                } else {
                    visitor::walk_expr(self, expr);
                }
            }
        }
    }
}
