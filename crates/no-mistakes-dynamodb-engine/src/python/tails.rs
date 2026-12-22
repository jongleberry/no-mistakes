use super::{
    response::exhaustion,
    retry::{assignment, key},
};
use crate::native_retry::Path;
use ruff_python_ast::{ExceptHandler, Stmt};
use ruff_text_size::Ranged;
use std::collections::HashMap;

// Scope analysis remains in the walker. Index only the lexical continuations
// of nested retries, keyed by the loop position within this parsed module.
pub(super) fn record<'a>(
    body: &'a [Stmt],
    tails: &mut Vec<&'a [Stmt]>,
    paths: &mut HashMap<u32, Path>,
) {
    for (i, stmt) in body.iter().enumerate() {
        tails.push(&body[i + 1..]);
        match stmt {
            Stmt::If(branch) => {
                record(&branch.body, tails, paths);
                for arm in &branch.elif_else_clauses {
                    record(&arm.body, tails, paths);
                }
            }
            Stmt::With(block) => record(&block.body, tails, paths),
            Stmt::Try(t) => {
                record(&t.finalbody, tails, paths);
                tails.push(&t.finalbody);
                for handler in &t.handlers {
                    let ExceptHandler::ExceptHandler(h) = handler;
                    record(&h.body, tails, paths);
                }
                record(&t.orelse, tails, paths);
                tails.push(&t.orelse);
                record(&t.body, tails, paths);
                tails.pop();
                tails.pop();
            }
            Stmt::For(f) if tails.len() > 1 => {
                if let [first, second, ..] = f.body.as_slice() {
                    if let (Some((out, value)), Some((pending, _))) =
                        (assignment(first), assignment(second))
                    {
                        if let Some(field) = value.as_call_expr().and_then(key) {
                            let rest = tails.iter().rev().flat_map(|slice| slice.iter());
                            paths.insert(
                                f.start().to_u32(),
                                exhaustion(rest, pending, out, field, true),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
        tails.pop();
    }
}
