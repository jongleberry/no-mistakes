mod flow;
mod helpers;
mod mutate;
mod overwrite;
use super::Tail;
use crate::flow_index::FlowIndex;
use crate::native_retry::{after, branches, Exit, Path};
use crate::ts::literals::unwrap_ast;
use helpers::{carried, empty, nonempty, reject, scopes_pending, Targets};
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

pub(super) fn finish<'b>(
    flow: &FlowIndex,
    pending: &str,
    pending_decl: Option<usize>,
    response: Option<&str>,
    retry_start: usize,
    outer: &'b [Tail<'b, 'b>],
) -> Path {
    let scoped = outer
        .iter()
        .any(|t| matches!(t, Tail::Loop { stmt, .. } if scopes_pending(stmt, pending_decl)));
    let mut uses = Uses {
        flow,
        pending,
        response,
        in_scope: !scoped,
        found: false,
        labels: Vec::new(),
        outer,
    };
    let mut targets = Targets {
        next: after(false, Exit::Success),
        thrown: after(false, Exit::Failure),
        broken: Path::Preserve,
        continued: Path::Preserve,
    };
    for tail in outer {
        match tail {
            Tail::Body(body) => targets.next = uses.block(body, targets),
            Tail::Finally(body) => targets = uses.finally(body, targets),
            Tail::Catch(body) => targets.thrown = uses.block(body, targets),
            Tail::Switch { label } => {
                targets.broken = targets.next;
                if let Some(name) = label {
                    uses.labels.push((name, targets.broken, None));
                }
            }
            Tail::Loop { stmt, label } => {
                let after_loop = targets.next;
                targets.broken = after_loop;
                targets.continued =
                    carried(stmt, pending, pending_decl, retry_start).next_chunk(after_loop);
                targets.next = targets.continued;
                uses.in_scope |= scopes_pending(stmt, pending_decl);
                if let Some(name) = label {
                    uses.labels
                        .push((name, targets.broken, Some(targets.continued)));
                }
            }
        }
    }
    targets.next
}

struct Uses<'a, 'b> {
    flow: &'a FlowIndex,
    pending: &'a str,
    response: Option<&'a str>,
    in_scope: bool,
    found: bool,
    labels: Vec<(&'a str, Path, Option<Path>)>,
    outer: &'b [Tail<'b, 'b>],
}

impl<'a> Visit<'a> for Uses<'_, '_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.found |= id.name == self.pending || Some(id.name.as_str()) == self.response;
    }
}

impl Uses<'_, '_> {
    fn finally(&mut self, body: &[Statement<'_>], t: Targets) -> Targets {
        let mut run = |next| self.block(body, Targets { next, ..t });
        Targets {
            next: run(t.next),
            broken: run(t.broken),
            continued: run(t.continued),
            ..t
        }
    }

    fn jump(
        &self,
        label: Option<&oxc_ast::ast::LabelIdentifier<'_>>,
        unlabeled: Path,
        is_continue: bool,
    ) -> Path {
        let Some(l) = label else { return unlabeled };
        self.labels
            .iter()
            .rev()
            .find(|(name, _, _)| *name == l.name.as_str())
            .and_then(|(_, b, c)| if is_continue { *c } else { Some(*b) })
            .unwrap_or(Path::Preserve)
    }

    fn block(&mut self, body: &[Statement<'_>], mut targets: Targets) -> Path {
        for stmt in body.iter().rev() {
            targets.next = self.statement(stmt, targets);
        }
        targets.next
    }

    fn switch_stmt(&mut self, s: &oxc_ast::ast::SwitchStatement<'_>, t: Targets) -> Path {
        let mut arm = Targets {
            broken: t.next,
            ..t
        };
        let mut result = None;
        for case in s.cases.iter().rev() {
            arm.next = self.block(&case.consequent, arm);
            result = Some(result.map_or(arm.next, |other| branches(arm.next, other)));
        }
        let path = result.unwrap_or(t.next);
        if s.cases.iter().any(|c| c.test.is_none()) {
            path
        } else {
            branches(path, t.next)
        }
    }

    fn statement(&mut self, stmt: &Statement<'_>, t: Targets) -> Path {
        let exit = match stmt {
            Statement::ThrowStatement(_) => return t.thrown,
            Statement::BreakStatement(b) => return self.jump(b.label.as_ref(), t.broken, false),
            Statement::ContinueStatement(c) => {
                return self.jump(c.label.as_ref(), t.continued, true)
            }
            Statement::BlockStatement(b) => return self.block(&b.body, t),
            Statement::TryStatement(b) => {
                let mut inner = match &b.finalizer {
                    Some(f) => self.finally(&f.body, t),
                    None => t,
                };
                if let Some(c) = &b.handler {
                    inner.thrown = self.block(&c.body.body, inner);
                }
                return self.block(&b.block.body, inner);
            }
            Statement::SwitchStatement(s) => return self.switch_stmt(s, t),
            Statement::IfStatement(i) => {
                if self.in_scope && nonempty(self.flow, &i.test, self.pending) {
                    return self.statement(&i.consequent, t);
                }
                if self.in_scope && empty(self.flow, &i.test, self.pending) {
                    return i
                        .alternate
                        .as_ref()
                        .map_or(t.next, |a| self.statement(a, t));
                }
                if self.in_scope {
                    self.found = false;
                    self.visit_expression(&i.test);
                    if self.found {
                        return Path::Preserve;
                    }
                }
                return branches(
                    self.statement(&i.consequent, t),
                    i.alternate
                        .as_ref()
                        .map_or(t.next, |a| self.statement(a, t)),
                );
            }
            Statement::ReturnStatement(r) => match r.argument.as_ref().map(unwrap_ast) {
                Some(Expression::Identifier(v))
                    if self.in_scope
                        && (v.name == self.pending || Some(v.name.as_str()) == self.response) =>
                {
                    return Path::Return;
                }
                Some(Expression::CallExpression(c)) if reject(self.flow, &c.callee) => {
                    Exit::Failure
                }
                _ => Exit::Success,
            },
            _ if self.overwrites(stmt) => return t.next,
            _ => Exit::Next(t.next),
        };
        if !self.in_scope {
            return after(false, exit);
        }
        self.found = false;
        self.visit_statement(stmt);
        after(self.found, exit)
    }
}
