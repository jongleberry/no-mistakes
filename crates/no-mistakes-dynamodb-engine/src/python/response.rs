use super::retry::{assignment, key, name, returned_call, subset, Proof};
use super::{bindings::Scope, Walker};
use crate::native_retry::Path;
use ruff_python_ast::{helpers::any_over_stmt, CmpOp, Expr, Stmt, StmtIf};
use ruff_text_size::Ranged;

pub(super) fn exits(i: &StmtIf) -> bool {
    i.elif_else_clauses.is_empty()
        && matches!(
            i.body.last(),
            Some(Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_))
        )
}

pub(super) fn nonempty(i: &StmtIf, id: &str, field: &str) -> bool {
    if subset(&i.test, id, field) {
        return true;
    }
    let Expr::Compare(test) = i.test.as_ref() else {
        return false;
    };
    matches!(&*test.ops, [CmpOp::Gt | CmpOp::NotEq])
        && matches!(&*test.operands,[_,v] if super::syntax::int_literal(v)==Some(0))
        && matches!(&test.operands[0],Expr::Call(c) if name(&c.func)==Some("len") &&
            matches!(&*c.arguments.args,[v] if subset(v,id,field)))
}

fn leftovers(i: &StmtIf, id: &str, field: &str) -> Path {
    let only = i.body.len() == 1;
    match i.body.last() {
        Some(Stmt::Raise(_)) => Path::Checked,
        Some(Stmt::Break(_) | Stmt::Continue(_)) if only => Path::Discard,
        Some(Stmt::Return(r)) => match r.value.as_deref() {
            None | Some(Expr::NoneLiteral(_)) if only => Path::Discard,
            Some(value) if name(value) == Some(id) || subset(value, id, field) => Path::Checked,
            Some(Expr::Call(c))
                if matches!(
                    name(&c.func),
                    Some("RuntimeError" | "ValueError" | "Exception" | "OSError")
                ) =>
            {
                Path::Checked
            }
            _ => Path::Uncertain,
        },
        _ => Path::Uncertain,
    }
}

fn outside(body: &[Stmt], whole_scope: bool) -> Option<Proof> {
    let (stmt, tail) = body.split_first()?;
    let (call, path) = match stmt {
        Stmt::Return(r) => (returned_call(r.value.as_deref()?)?, Path::Return),
        Stmt::Expr(e) => (e.value.as_call_expr()?, Path::Discard),
        _ => {
            let (id, value) = assignment(stmt)?;
            let call = value.as_call_expr()?;
            let key = key(call)?;
            let path = tail.iter().find_map(|s| direct(s, id, key));
            let end = if whole_scope {
                Path::Discard
            } else {
                Path::Uncertain
            };
            (call, path.unwrap_or(end))
        }
    };
    Some(Proof(call.start().to_u32(), path))
}

impl Walker<'_> {
    pub(super) fn stmts(&mut self, body: &[Stmt], scope: &mut Scope) -> bool {
        self.walk_body(body, scope, false)
    }
    pub(super) fn scope_body(&mut self, body: &[Stmt], scope: &mut Scope) {
        super::tails::record(body, scope, &mut self.tails);
        self.walk_body(body, scope, true);
    }
    fn walk_body(&mut self, body: &[Stmt], scope: &mut Scope, whole_scope: bool) -> bool {
        for (index, stmt) in body.iter().enumerate() {
            let prev = self.retry;
            if !self.collect_only {
                self.retry = prev
                    .filter(|proof| stmt.range().contains(proof.0.into()))
                    .or_else(|| outside(&body[index..], whole_scope));
                if let Stmt::For(f) = stmt {
                    let path = self.tails.get(&f.start().to_u32()).copied();
                    let mut inner = scope.clone();
                    super::bindings::hide_target(&f.target, &mut inner);
                    self.retry = super::retry::inside(
                        &f.body,
                        super::retry::bounded(&f.iter, scope),
                        &inner,
                        Some(&f.target),
                        path.unwrap_or(Path::Preserve),
                    );
                }
            }
            let live = self.stmt(stmt, scope);
            self.retry = prev;
            if !live {
                return false;
            }
        }
        true
    }
}

fn direct(stmt: &Stmt, id: &str, key: &str) -> Option<Path> {
    match stmt {
        Stmt::Return(r)
            if r.value
                .as_deref()
                .is_some_and(|v| name(v) == Some(id) || subset(v, id, key)) =>
        {
            Some(Path::Return)
        }
        Stmt::If(i) if nonempty(i, id, key) => Some(leftovers(i, id, key)),
        _ if any_over_stmt(stmt, |e| name(e) == Some(id)) => Some(Path::Uncertain),
        Stmt::Return(_) | Stmt::Raise(_) => Some(Path::Discard),
        _ => None,
    }
}
