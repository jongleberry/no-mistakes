mod exits;
use super::{
    bindings::{Binding, Scope},
    retry::{assignment, key},
};
use crate::native_retry::Path;
use ruff_python_ast::{ExceptHandler, Expr, Stmt};
use ruff_text_size::Ranged;
use std::collections::HashMap;

enum Tail<'a> {
    Body(&'a [Stmt]),
    Finally(&'a [Stmt]),
    Handlers(&'a [ExceptHandler]),
    Loop {
        stmt: &'a Stmt,
        target: Option<&'a Expr>,
        body: &'a [Stmt],
        outer_bindings: Vec<&'a str>,
    },
}

// Scope analysis remains in the walker. Index only the lexical continuations
// of nested retries, keyed by the loop position within this parsed module.
pub(super) fn record<'a>(body: &'a [Stmt], bindings: &'a Scope, paths: &mut HashMap<u32, Path>) {
    let mut tails = Vec::new();
    let mut declared: Vec<&str> = bindings
        .iter()
        .filter(|(_, b)| matches!(b, Binding::Local | Binding::NoneValue))
        .map(|(k, _)| k.as_str())
        .collect();
    walk(body, &mut tails, paths, body, &mut declared);
}

fn walk<'a>(
    body: &'a [Stmt],
    tails: &mut Vec<Tail<'a>>,
    paths: &mut HashMap<u32, Path>,
    scope: &'a [Stmt],
    declared: &mut Vec<&'a str>,
) {
    let base = declared.len();
    for (i, stmt) in body.iter().enumerate() {
        tails.push(Tail::Body(&body[i + 1..]));
        match stmt {
            Stmt::If(branch) => {
                walk(&branch.body, tails, paths, scope, declared);
                for arm in &branch.elif_else_clauses {
                    walk(&arm.body, tails, paths, scope, declared);
                }
            }
            Stmt::Match(m) => {
                for case in &m.cases {
                    walk(&case.body, tails, paths, scope, declared);
                }
            }
            Stmt::With(block) => {
                let mark = declared.len();
                for item in &block.items {
                    if let Some(vars) = &item.optional_vars {
                        collect_target(vars, declared);
                    }
                }
                walk(&block.body, tails, paths, scope, declared);
                declared.truncate(mark);
            }
            Stmt::Try(t) => {
                walk(&t.finalbody, tails, paths, scope, declared);
                if !t.finalbody.is_empty() {
                    tails.push(Tail::Finally(&t.finalbody));
                }
                for handler in &t.handlers {
                    let ExceptHandler::ExceptHandler(h) = handler;
                    walk(&h.body, tails, paths, scope, declared);
                }
                walk(&t.orelse, tails, paths, scope, declared);
                tails.push(Tail::Handlers(&t.handlers));
                tails.push(Tail::Body(&t.orelse));
                walk(&t.body, tails, paths, scope, declared);
                tails.pop();
                tails.pop();
                if !t.finalbody.is_empty() {
                    tails.pop();
                }
            }
            Stmt::For(f) => {
                if f.orelse.is_empty() {
                    if let Some((out, pending, key)) = batch(&f.body) {
                        let captured = scope.iter().any(|s| match s {
                            Stmt::Nonlocal(n) => n.names.iter().any(|id| id.as_str() == pending),
                            Stmt::Global(n) => n.names.iter().any(|id| id.as_str() == pending),
                            _ => false,
                        });
                        if !captured {
                            paths.insert(
                                f.start().to_u32(),
                                exits::finish(scope, tails, f.start().to_u32(), pending, out, key),
                            );
                        }
                        tails.pop();
                        continue;
                    }
                }
                walk(&f.orelse, tails, paths, scope, declared);
                tails.push(Tail::Loop {
                    stmt,
                    target: Some(&f.target),
                    body: &f.body,
                    outer_bindings: declared.clone(),
                });
                walk(&f.body, tails, paths, scope, declared);
                tails.pop();
            }
            Stmt::While(w) => {
                walk(&w.orelse, tails, paths, scope, declared);
                tails.push(Tail::Loop {
                    stmt,
                    target: None,
                    body: &w.body,
                    outer_bindings: declared.clone(),
                });
                walk(&w.body, tails, paths, scope, declared);
                tails.pop();
            }
            _ => {}
        }
        tails.pop();
        collect_stmt_bindings(stmt, declared);
    }
    declared.truncate(base);
}

fn collect_stmt_bindings<'a>(stmt: &'a Stmt, out: &mut Vec<&'a str>) {
    match stmt {
        Stmt::Assign(a) => {
            for t in &a.targets {
                collect_target(t, out);
            }
        }
        Stmt::AnnAssign(a) => collect_target(&a.target, out),
        Stmt::For(f) => collect_target(&f.target, out),
        Stmt::With(w) => {
            for item in &w.items {
                if let Some(vars) = &item.optional_vars {
                    collect_target(vars, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn collect_target<'a>(expr: &'a Expr, out: &mut Vec<&'a str>) {
    match expr {
        Expr::Name(n) => out.push(n.id.as_str()),
        Expr::Tuple(t) => t.elts.iter().for_each(|e| collect_target(e, out)),
        Expr::List(l) => l.elts.iter().for_each(|e| collect_target(e, out)),
        Expr::Starred(s) => collect_target(&s.value, out),
        _ => {}
    }
}

fn batch(body: &[Stmt]) -> Option<(&str, &str, &str)> {
    let (out, value) = assignment(body.first()?)?;
    Some((
        out,
        assignment(body.get(1)?)?.0,
        key(value.as_call_expr()?)?,
    ))
}
