use super::{
    response::step,
    retry::{assignment, key},
};
use crate::native_retry::Path;
use ruff_python_ast::{ExceptHandler, Stmt};
use ruff_text_size::Ranged;
use std::collections::HashMap;

// Scope analysis remains in the walker. Index only the lexical continuations
// of nested retries, keyed by the loop position within this parsed module.
pub(super) fn record(body: &[Stmt], paths: &mut HashMap<u32, Path>) {
    let mut tails = Vec::new();
    walk(body, &mut tails, paths, body);
}

fn walk<'a>(
    body: &'a [Stmt],
    tails: &mut Vec<&'a [Stmt]>,
    paths: &mut HashMap<u32, Path>,
    scope: &[Stmt],
) {
    for (i, stmt) in body.iter().enumerate() {
        tails.push(&body[i + 1..]);
        match stmt {
            Stmt::If(branch) => {
                walk(&branch.body, tails, paths, scope);
                for arm in &branch.elif_else_clauses {
                    walk(&arm.body, tails, paths, scope);
                }
            }
            Stmt::With(block) => walk(&block.body, tails, paths, scope),
            Stmt::Try(t) => {
                walk(&t.finalbody, tails, paths, scope);
                tails.push(&t.finalbody);
                for handler in &t.handlers {
                    let ExceptHandler::ExceptHandler(h) = handler;
                    walk(&h.body, tails, paths, scope);
                }
                walk(&t.orelse, tails, paths, scope);
                tails.push(&t.orelse);
                walk(&t.body, tails, paths, scope);
                tails.pop();
                tails.pop();
            }
            Stmt::For(f) if f.orelse.is_empty() => {
                if let Some((out, pending, key)) = batch(&f.body) {
                    let captured = scope.iter().any(|s| match s {
                        Stmt::Nonlocal(n) => n.names.iter().any(|id| id.as_str() == pending),
                        Stmt::Global(n) => n.names.iter().any(|id| id.as_str() == pending),
                        _ => false,
                    });
                    if !captured {
                        let mut rest = tails.iter().rev().flat_map(|b| b.iter());
                        let path = rest.find_map(|s| step(s, Some(pending), out, key));
                        paths.insert(f.start().to_u32(), path.unwrap_or(Path::Discard));
                    }
                }
            }
            _ => {}
        }
        tails.pop();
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
