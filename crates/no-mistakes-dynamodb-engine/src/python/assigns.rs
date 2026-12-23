use super::bindings::Binding;
use super::scope_flow::{self, collect_target_names, collect_walrus};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{ExceptHandler, Expr, Stmt};
use std::collections::HashSet;

/// Names that a `global` or `nonlocal` statement lets another function write.
pub fn collect_rebound(stmts: &[Stmt]) -> HashSet<String> {
    struct Rebound(HashSet<String>);
    impl<'ast> Visitor<'ast> for Rebound {
        fn visit_stmt(&mut self, stmt: &'ast Stmt) {
            let names = match stmt {
                Stmt::Global(node) => &node.names,
                Stmt::Nonlocal(node) => &node.names,
                _ => return visitor::walk_stmt(self, stmt),
            };
            self.0.extend(names.iter().map(ToString::to_string));
        }
    }
    let mut rebound = Rebound(HashSet::new());
    rebound.visit_body(stmts);
    rebound.0
}

/// A `None` in such a name proves nothing about what a later read sees.
pub(super) fn unless_rebound(
    target: &Expr,
    bound: Option<Binding>,
    rebound: &HashSet<String>,
) -> Option<Binding> {
    let written_elsewhere =
        matches!(target, Expr::Name(name) if rebound.contains(name.id.as_str()));
    bound.filter(|bound| !written_elsewhere || *bound != Binding::NoneValue)
}

pub fn collect_assigned(stmts: &[Stmt], out: &mut HashSet<String>) {
    for stmt in stmts {
        collect_stmt(stmt, out);
    }
}

fn collect_stmt(stmt: &Stmt, out: &mut HashSet<String>) {
    match stmt {
        Stmt::Assign(n) => {
            collect_walrus(&n.value, out);
            n.targets.iter().for_each(|t| mark_target(t, out));
        }
        Stmt::AnnAssign(n) => {
            if let Some(v) = &n.value {
                collect_walrus(v, out);
            }
            mark_target(&n.target, out);
        }
        Stmt::AugAssign(n) => {
            collect_walrus(&n.value, out);
            mark_target(&n.target, out);
        }
        Stmt::Delete(n) => n.targets.iter().for_each(|t| mark_target(t, out)),
        Stmt::TypeAlias(n) => collect_target_names(&n.name, out),
        Stmt::Import(n) => collect_imports(&n.names, true, out),
        Stmt::ImportFrom(n) => collect_imports(&n.names, false, out),
        Stmt::If(n) => collect_if(n, out),
        Stmt::For(n) => {
            collect_walrus(&n.iter, out);
            mark_target(&n.target, out);
            collect_assigned(&n.body, out);
            collect_assigned(&n.orelse, out);
        }
        Stmt::While(n) => {
            collect_walrus(&n.test, out);
            collect_assigned(&n.body, out);
            collect_assigned(&n.orelse, out);
        }
        Stmt::With(n) => collect_with(n, out),
        Stmt::Try(n) => collect_try(n, out),
        Stmt::Match(n) => {
            collect_walrus(&n.subject, out);
            for case in &n.cases {
                scope_flow::collect_pattern_names(&case.pattern, out);
                if let Some(guard) = &case.guard {
                    collect_walrus(guard, out);
                }
                collect_assigned(&case.body, out);
            }
        }
        Stmt::FunctionDef(n) => {
            n.decorator_list
                .iter()
                .for_each(|d| collect_walrus(&d.expression, out));
            n.parameters
                .iter_non_variadic_params()
                .filter_map(|p| p.default.as_deref())
                .for_each(|d| collect_walrus(d, out));
            out.insert(n.name.to_string());
        }
        Stmt::ClassDef(n) => {
            n.decorator_list
                .iter()
                .for_each(|d| collect_walrus(&d.expression, out));
            if let Some(args) = &n.arguments {
                args.args.iter().for_each(|a| collect_walrus(a, out));
                args.keywords
                    .iter()
                    .for_each(|k| collect_walrus(&k.value, out));
            }
            out.insert(n.name.to_string());
        }
        Stmt::Expr(n) => collect_walrus(&n.value, out),
        Stmt::Return(n) => {
            if let Some(v) = &n.value {
                collect_walrus(v, out);
            }
        }
        Stmt::Raise(n) => {
            for expr in [n.exc.as_deref(), n.cause.as_deref()].into_iter().flatten() {
                collect_walrus(expr, out);
            }
        }
        Stmt::Assert(n) => {
            collect_walrus(&n.test, out);
            if let Some(msg) = &n.msg {
                collect_walrus(msg, out);
            }
        }
        Stmt::Global(_)
        | Stmt::Nonlocal(_)
        | Stmt::Pass(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::IpyEscapeCommand(_) => {}
    }
}

fn collect_imports(names: &[ruff_python_ast::Alias], dotted: bool, out: &mut HashSet<String>) {
    for alias in names {
        let local = alias.asname.as_ref().map_or_else(
            || {
                if dotted {
                    alias
                        .name
                        .as_str()
                        .split('.')
                        .next()
                        .unwrap_or(alias.name.as_str())
                } else {
                    alias.name.as_str()
                }
            },
            |n| n.as_str(),
        );
        out.insert(local.to_owned());
    }
}

fn collect_if(node: &ruff_python_ast::StmtIf, out: &mut HashSet<String>) {
    collect_walrus(&node.test, out);
    collect_assigned(&node.body, out);
    for clause in &node.elif_else_clauses {
        if let Some(test) = &clause.test {
            collect_walrus(test, out);
        }
        collect_assigned(&clause.body, out);
    }
}

fn collect_with(node: &ruff_python_ast::StmtWith, out: &mut HashSet<String>) {
    for item in &node.items {
        collect_walrus(&item.context_expr, out);
        if let Some(var) = &item.optional_vars {
            mark_target(var, out);
        }
    }
    collect_assigned(&node.body, out);
}

fn collect_try(node: &ruff_python_ast::StmtTry, out: &mut HashSet<String>) {
    for body in [&node.body, &node.orelse, &node.finalbody] {
        collect_assigned(body, out);
    }
    for handler in &node.handlers {
        let ExceptHandler::ExceptHandler(inner) = handler;
        if let Some(ty) = &inner.type_ {
            collect_walrus(ty, out);
        }
        if let Some(name) = &inner.name {
            out.insert(name.to_string());
        }
        collect_assigned(&inner.body, out);
    }
}

fn mark_target(target: &Expr, out: &mut HashSet<String>) {
    scope_flow::visit_target_subexprs(target, &mut |e| collect_walrus(e, out));
    collect_target_names(target, out);
}
