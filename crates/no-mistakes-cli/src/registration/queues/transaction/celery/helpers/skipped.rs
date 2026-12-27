//! Once replay is bounded, retain the old origins but lose proof that a
//! captured binding (or the input of a lazy iterator) is still unchanged.
use super::{frames, lexical, BTreeSet, Binding, ClosureCall, Effects, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::ScopeBinding;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprContext, Stmt, StmtFunctionDef};

#[derive(Default)]
pub(super) struct Writes {
    calls: BTreeSet<String>,
    shared: BTreeSet<String>,
    assigned: BTreeSet<String>,
    mutated: BTreeSet<String>,
}

impl Writes {
    fn capture(&mut self, mut value: &Expr) {
        loop {
            match value {
                Expr::Name(n) => {
                    self.mutated.insert(n.id.to_string());
                    return;
                }
                Expr::Attribute(a) => value = &a.value,
                Expr::Subscript(s) => value = &s.value,
                _ => return,
            }
        }
    }
}

impl<'ast> Visitor<'ast> for Writes {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::Nonlocal(n) => self.shared.extend(n.names.iter().map(ToString::to_string)),
            Stmt::Global(n) => self.shared.extend(n.names.iter().map(ToString::to_string)),
            Stmt::FunctionDef(n) => {
                self.assigned.insert(n.name.to_string());
            }
            Stmt::ClassDef(n) => {
                self.assigned.insert(n.name.to_string());
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Lambda(_) => return,
            Expr::Name(n) if n.ctx != ExprContext::Load => {
                self.assigned.insert(n.id.to_string());
            }
            Expr::Attribute(a) if a.ctx != ExprContext::Load => self.capture(&a.value),
            Expr::Subscript(s) if s.ctx != ExprContext::Load => self.capture(&s.value),
            Expr::Call(call) => {
                if let Expr::Name(n) = call.func.as_ref() {
                    self.calls.insert(n.id.to_string());
                }
                if let Expr::Attribute(a) = call.func.as_ref() {
                    if matches!(
                        a.attr.as_str(),
                        "append"
                            | "extend"
                            | "insert"
                            | "remove"
                            | "clear"
                            | "pop"
                            | "reverse"
                            | "sort"
                            | "update"
                            | "__setitem__"
                            | "__delitem__"
                            | "__next__"
                    ) {
                        self.capture(&a.value);
                    }
                }
                if matches!(call.func.as_ref(), Expr::Name(n) if matches!(n.id.as_str(), "list" | "tuple" | "next" | "set" | "sum"))
                {
                    if let Some(arg) = call.arguments.args.first() {
                        self.capture(arg);
                    }
                }
            }
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}

mod inputs;

impl Writes {
    fn scan(node: &StmtFunctionDef) -> Self {
        let mut writes = Writes::default();
        for stmt in &node.body {
            writes.visit_stmt(stmt);
        }
        writes
            .mutated
            .retain(|name| writes.shared.contains(name) || !lexical::declares(node, name));
        writes
    }
}

impl Effects {
    // Follow known sibling calls without replaying bodies. A diamond or
    // cycle in the skipped graph must not recreate the expansion problem.
    fn changed_names(&mut self, id: u32, scope: &Scope) -> inputs::Changes {
        let mut changed = inputs::Changes::default();
        let mut pending = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some((_, node)) = self.nested.get(&id) else {
                continue;
            };
            let writes = self.skipped.entry(id).or_insert_with(|| Writes::scan(node));
            changed.mutated.extend(writes.mutated.iter().cloned());
            changed
                .names
                .extend(writes.shared.intersection(&writes.assigned).cloned());
            for name in &writes.calls {
                if let Some(Binding::Helper(helper)) = scope.get(name) {
                    if helper.nested && !helper.generator && !lexical::declares(node, name) {
                        pending.push(helper.id);
                    }
                }
            }
        }
        changed.names.extend(changed.mutated.iter().cloned());
        changed
    }

    pub(super) fn skip(
        &mut self,
        id: u32,
        scope: &Scope,
        caller: &mut Scope,
        pending: &mut [ClosureCall],
        eager: &[u32],
    ) {
        let changed = self.changed_names(id, scope);
        if changed.names.is_empty() {
            return;
        }
        for (name, binding) in scope {
            if !changed.names.contains(name) && !changed.affects_generator(binding, scope) {
                continue;
            }
            let mut uncertain = binding.to_uncertain();
            if let Binding::Uncertain(value) = &mut uncertain {
                value.changed_by_skip = true;
            }
            frames::propagate(name, &uncertain, true, caller, pending, eager, false);
        }
    }
}

pub(in super::super) fn changed_item(binding: Binding) -> Option<Binding> {
    match binding {
        Binding::Uncertain(mut u) if u.changed_by_skip => {
            u.task = true;
            Some(Binding::Uncertain(u))
        }
        _ => None,
    }
}
