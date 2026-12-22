use super::helpers::{reject, Targets};
use super::slot::{assignment, Probe};
use super::Scan;
use crate::native_retry::{after, branches, Exit, Path};
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

pub(super) struct Uses<'s, 'a, 'b, 'p> {
    pub(super) scan: Scan<'s, 'a, 'b>,
    // The names that hold the leftovers here; empty never matches.
    pub(super) pending: &'s str,
    response: Option<&'s str>,
    pub(super) slot: Option<&'p str>,
    pub(super) probe: Option<&'s Probe<'p>>,
    // Set once a probe is inside the loop that overwrites its slot.
    left: bool,
    pub(super) seen: Option<Path>,
    pub(super) in_scope: bool,
    pub(super) outer: Option<&'b Statement<'a>>,
    pub(super) found: bool,
    pub(super) labels: Vec<(&'a str, Path, Option<Path>)>,
}

impl<'a> Visit<'a> for Uses<'_, '_, '_, '_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.found |= self.holds(&id.name);
    }
}

impl<'s, 'a, 'b, 'p: 's> Uses<'s, 'a, 'b, 'p> {
    pub(super) fn new(
        scan: Scan<'s, 'a, 'b>,
        probe: Option<&'s Probe<'p>>,
        in_scope: bool,
    ) -> Self {
        let tracked = probe.is_none_or(|p| p.fed == crate::carriers::Carry::Yes);
        Self {
            scan,
            pending: if tracked { scan.pending } else { "" },
            response: scan.response.filter(|_| tracked),
            slot: probe.and_then(|p| p.after.then_some(p.name)),
            probe,
            left: false,
            seen: None,
            in_scope,
            outer: None,
            found: false,
            labels: Vec::new(),
        }
    }

    pub(super) fn enter(&mut self, probe: &'s Probe<'p>) {
        (self.pending, self.response) = (self.scan.pending, self.scan.response);
        self.slot = Some(probe.name);
        self.left = true;
    }

    fn holds(&self, id: &str) -> bool {
        id == self.pending || Some(id) == self.response || Some(id) == self.slot
    }

    pub(super) fn finally(&mut self, body: &[Statement<'a>], t: Targets) -> Targets {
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

    pub(super) fn block(&mut self, body: &[Statement<'a>], mut targets: Targets) -> Path {
        for stmt in body.iter().rev() {
            targets.next = self.statement(stmt, targets);
        }
        targets.next
    }

    // A plain `=` to an outer variable. `Some` skips it as a save.
    fn overwrite(&mut self, stmt: &Statement<'a>, t: Targets) -> Option<Path> {
        let a = assignment(stmt)?;
        if let Some(probe) = self.probe {
            if probe.at == a.span {
                self.seen = Some(self.seen.map_or(t.next, |seen| branches(seen, t.next)));
                return Some(t.next);
            }
            return None;
        }
        let outer = self.outer.filter(|_| self.in_scope)?;
        self.scan.lost(outer, a).then_some(t.next)
    }

    pub(super) fn statement(&mut self, stmt: &Statement<'a>, t: Targets) -> Path {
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
            Statement::IfStatement(i) => return self.branch(i, t),
            // Leaving the loop keeps the slot.
            Statement::ReturnStatement(_) if self.left => return Path::Checked,
            Statement::ReturnStatement(r) => match r.argument.as_ref().map(unwrap_ast) {
                Some(Expression::Identifier(v)) if self.in_scope && self.holds(&v.name) => {
                    return Path::Return;
                }
                Some(Expression::CallExpression(c)) if reject(self.scan.flow, &c.callee) => {
                    Exit::Failure
                }
                _ => Exit::Success,
            },
            _ => {
                if let Some(path) = self.overwrite(stmt, t) {
                    return path;
                }
                Exit::Next(t.next)
            }
        };
        if !self.in_scope {
            return after(false, exit);
        }
        self.found = false;
        self.visit_statement(stmt);
        after(self.found, exit)
    }
}
