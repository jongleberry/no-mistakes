use ruff_python_ast::{Expr, Stmt};
use std::collections::HashSet;

pub(super) fn invalidate(stmts: &[Stmt], scope: &mut super::bindings::Scope) {
    let mut assigned = HashSet::new();
    collect_assigned(stmts, &mut assigned);
    scope.retain(|key, _| !assigned.contains(key.as_str()));
}

pub(super) fn collect_assigned(stmts: &[Stmt], out: &mut HashSet<String>) {
    for stmt in stmts {
        collect_stmt(stmt, out);
    }
}

fn collect_stmt(stmt: &Stmt, out: &mut HashSet<String>) {
    match stmt {
        Stmt::Assign(node) => node.targets.iter().for_each(|t| collect_target(t, out)),
        Stmt::AnnAssign(node) => collect_target(&node.target, out),
        Stmt::AugAssign(node) => collect_target(&node.target, out),
        Stmt::Delete(node) => node.targets.iter().for_each(|t| collect_target(t, out)),
        Stmt::Import(node) => collect_imports(&node.names, true, out),
        Stmt::ImportFrom(node) => collect_imports(&node.names, false, out),
        Stmt::If(node) => collect_if(node, out),
        Stmt::For(node) => {
            collect_target(&node.target, out);
            collect_assigned(&node.body, out);
            collect_assigned(&node.orelse, out);
        }
        Stmt::While(node) => {
            collect_assigned(&node.body, out);
            collect_assigned(&node.orelse, out);
        }
        Stmt::With(node) => collect_with(node, out),
        Stmt::Try(node) => collect_try(node, out),
        Stmt::Match(node) => node
            .cases
            .iter()
            .for_each(|c| collect_assigned(&c.body, out)),
        Stmt::FunctionDef(node) => {
            out.insert(node.name.to_string());
        }
        Stmt::ClassDef(node) => {
            out.insert(node.name.to_string());
        }
        _ => {}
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
    collect_assigned(&node.body, out);
    node.elif_else_clauses
        .iter()
        .for_each(|c| collect_assigned(&c.body, out));
}

fn collect_with(node: &ruff_python_ast::StmtWith, out: &mut HashSet<String>) {
    node.items
        .iter()
        .filter_map(|i| i.optional_vars.as_deref())
        .for_each(|v| collect_target(v, out));
    collect_assigned(&node.body, out);
}

fn collect_try(node: &ruff_python_ast::StmtTry, out: &mut HashSet<String>) {
    for body in [&node.body, &node.orelse, &node.finalbody] {
        collect_assigned(body, out);
    }
    for handler in &node.handlers {
        let ruff_python_ast::ExceptHandler::ExceptHandler(inner) = handler;
        if let Some(name) = &inner.name {
            out.insert(name.to_string());
        }
        collect_assigned(&inner.body, out);
    }
}

fn collect_target(target: &Expr, out: &mut HashSet<String>) {
    match target {
        Expr::Name(name) => {
            out.insert(name.id.to_string());
        }
        Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| collect_target(e, out)),
        Expr::List(list) => list.elts.iter().for_each(|e| collect_target(e, out)),
        Expr::Starred(starred) => collect_target(&starred.value, out),
        _ => {}
    }
}
