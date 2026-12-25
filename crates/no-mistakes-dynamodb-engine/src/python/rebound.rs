//! Which names another function can rebind, per scope. A `None` in such a
//! name proves nothing about what a later read sees.
use super::bindings::{self, Binding, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtFunctionDef};
use std::collections::HashSet;

/// A `global` statement anywhere in the file can write the module binding.
pub(super) fn in_module(body: &[Stmt]) -> HashSet<String> {
    struct Globals(HashSet<String>);
    impl<'ast> Visitor<'ast> for Globals {
        fn visit_stmt(&mut self, stmt: &'ast Stmt) {
            if let Stmt::Global(node) = stmt {
                self.0.extend(node.names.iter().map(ToString::to_string));
            }
            visitor::walk_stmt(self, stmt);
        }
    }
    let mut globals = Globals(HashSet::new());
    globals.visit_body(body);
    globals.0
}

/// The names a function declares, and those of its own that a nested
/// function takes with `nonlocal`.
pub(super) fn in_function(node: &StmtFunctionDef) -> HashSet<String> {
    let mut names = Declarations::of(&node.body);
    names.declared.extend(names.taken);
    names.declared
}

/// A class body only declares: `nonlocal` in its methods looks past it.
pub(super) fn in_class(body: &[Stmt]) -> HashSet<String> {
    Declarations::of(body).declared
}

#[derive(Default)]
struct Declarations {
    /// `global` and `nonlocal` names of this scope.
    declared: HashSet<String>,
    /// Names that nested scopes take from this one or from further out.
    taken: HashSet<String>,
    nonlocals: HashSet<String>,
}

impl Declarations {
    fn of(body: &[Stmt]) -> Self {
        let mut found = Self::default();
        found.visit_body(body);
        found
    }

    fn take(&mut self, inner: Self, locals: &Scope) {
        let passed = inner.taken.into_iter();
        self.taken
            .extend(passed.filter(|name| !locals.contains_key(name)));
        self.taken.extend(inner.nonlocals);
    }
}

impl<'ast> Visitor<'ast> for Declarations {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::Global(node) => {
                self.declared
                    .extend(node.names.iter().map(ToString::to_string));
            }
            Stmt::Nonlocal(node) => {
                for name in &node.names {
                    self.declared.insert(name.to_string());
                    self.nonlocals.insert(name.to_string());
                }
            }
            Stmt::FunctionDef(node) => {
                let mut assigned = HashSet::new();
                super::assigns::collect_assigned(&node.body, &mut assigned);
                let mut locals: Scope = assigned
                    .into_iter()
                    .map(|name| (name, Binding::Local))
                    .collect();
                bindings::bind_params(&node.parameters, &mut locals, Binding::Local);
                self.take(Self::of(&node.body), &locals);
            }
            Stmt::ClassDef(node) => self.take(Self::of(&node.body), &Scope::new()),
            _ => visitor::walk_stmt(self, stmt),
        }
    }
}

pub(super) fn unless_rebound(
    target: &Expr,
    bound: Option<Binding>,
    rebound: &HashSet<String>,
) -> Option<Binding> {
    let written_elsewhere =
        matches!(target, Expr::Name(name) if rebound.contains(name.id.as_str()));
    bound.filter(|bound| !written_elsewhere || *bound != Binding::NoneValue)
}

/// The names that `a, b = None, None` leaves holding `None`.
pub(super) fn unpacked_nones<'a>(
    target: &'a Expr,
    value: &Expr,
    scope: &Scope,
    out: &mut Vec<&'a Expr>,
) {
    let (Some(targets), Some(values)) = (elements(target), elements(value)) else {
        return;
    };
    let starred = |e: &Expr| matches!(e, Expr::Starred(_));
    if targets.len() != values.len() || targets.iter().chain(values).any(starred) {
        return;
    }
    for (target, value) in targets.iter().zip(values) {
        if bindings::resolve_expr(value, scope) == Some(Binding::NoneValue) {
            out.push(target);
        } else {
            unpacked_nones(target, value, scope, out);
        }
    }
}

fn elements(expr: &Expr) -> Option<&[Expr]> {
    match expr {
        Expr::Tuple(tuple) => Some(&tuple.elts),
        Expr::List(list) => Some(&list.elts),
        _ => None,
    }
}
