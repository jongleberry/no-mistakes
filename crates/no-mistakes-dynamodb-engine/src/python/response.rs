use super::retry::{assignment, key, name, returned_call, subset, Proof};
use super::{bindings::Scope, Walker};
use crate::native_retry::Path;
use ruff_python_ast::{
    visitor::{self, Visitor},
    CmpOp, Expr, Stmt, StmtIf,
};
use ruff_text_size::Ranged;

struct Reads<'a> {
    id: &'a str,
    found: bool,
}

impl<'ast> Visitor<'ast> for Reads<'_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if name(expr) == Some(self.id) {
            self.found = true;
        } else {
            visitor::walk_expr(self, expr);
        }
    }
}

pub(super) fn exits(i: &StmtIf) -> bool {
    i.elif_else_clauses.is_empty()
        && matches!(
            i.body.last(),
            Some(Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_))
        )
}

fn nonempty(i: &StmtIf, id: &str, field: &str) -> bool {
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

fn usage(tail: &[Stmt], id: &str, field: &str, whole_scope: bool) -> Path {
    let mut reads = Reads { id, found: false };
    for stmt in tail {
        match stmt {
            Stmt::Return(r)
                if r.value
                    .as_deref()
                    .is_some_and(|v| name(v) == Some(id) || subset(v, id, field)) =>
            {
                return Path::Return
            }
            Stmt::If(i) if nonempty(i, id, field) => return leftovers(i, id, field),
            _ => {}
        }
        reads.visit_stmt(stmt);
        if reads.found {
            return Path::Uncertain;
        }
        if matches!(stmt, Stmt::Return(_) | Stmt::Raise(_)) {
            return Path::Discard;
        }
    }
    // Python control blocks do not end the lifetime of local names.
    if whole_scope {
        Path::Discard
    } else {
        Path::Uncertain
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
            (call, usage(tail, id, key(call)?, whole_scope))
        }
    };
    Some(Proof(call.start().to_u32(), path))
}

impl Walker<'_> {
    pub(super) fn stmts(&mut self, body: &[Stmt], scope: &mut Scope) -> bool {
        self.walk_body(body, scope, false)
    }
    pub(super) fn scope_body(&mut self, body: &[Stmt], scope: &mut Scope) {
        super::tails::record(body, &mut Vec::new(), &mut self.tails);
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
                    let mut inner = scope.clone();
                    super::bindings::hide_target(&f.target, &mut inner);
                    self.retry = super::retry::inside(
                        &f.body,
                        super::retry::bounded(&f.iter, scope),
                        &inner,
                        Some(&f.target),
                        |pending, out, key| {
                            if !f.orelse.is_empty() {
                                return Path::Uncertain;
                            }
                            let path = self.tails.get(&f.start().to_u32());
                            path.copied().unwrap_or_else(|| {
                                exhaustion(body[index + 1..].iter(), pending, out, key, whole_scope)
                            })
                        },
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

pub(super) fn exhaustion<'a>(
    tail: impl Iterator<Item = &'a Stmt>,
    pending: &str,
    out: &str,
    key: &str,
    whole: bool,
) -> Path {
    for stmt in tail {
        match stmt {
            Stmt::Return(r) => {
                return match r.value.as_deref() {
                    None | Some(Expr::NoneLiteral(_)) => Path::Discard,
                    Some(v)
                        if name(v) == Some(pending)
                            || name(v) == Some(out)
                            || subset(v, out, key) =>
                    {
                        Path::Return
                    }
                    Some(Expr::Call(_)) => Path::Uncertain,
                    _ => Path::Preserve,
                }
            }
            Stmt::Raise(_) => return Path::Checked,
            Stmt::If(i) if name(&i.test) == Some(pending) => return leftovers(i, pending, key),
            Stmt::If(i) if nonempty(i, out, key) => return leftovers(i, out, key),
            Stmt::Expr(_) | Stmt::Assign(_) => {}
            _ => return Path::Preserve,
        }
        for id in [pending, out] {
            let mut reads = Reads { id, found: false };
            reads.visit_stmt(stmt);
            if reads.found {
                return Path::Uncertain;
            }
        }
    }
    if whole {
        Path::Discard
    } else {
        Path::Preserve
    }
}
