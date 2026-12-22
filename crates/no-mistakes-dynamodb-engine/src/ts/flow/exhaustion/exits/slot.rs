//! A plain `=` to an outer variable inside the chunk loop. The next failing
//! chunk repeats it, so it saves the leftovers only when the path leaves the
//! loop, or the variable's earlier value is carried forward.
use super::flow::{flow, holds};
use super::helpers::mentions_id;
use super::transfers::transfers;
use super::Scan;
use crate::carriers::Carry;
use crate::native_retry::Path;
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, Statement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::AssignmentOperator;

pub(super) struct Probe<'p> {
    pub(super) at: Span,
    pub(super) name: &'p str,
    pub(super) outer: Span,
    pub(super) fed: Carry,
    pub(super) read_before: bool,
    // Whether the slot still stands for the leftovers after the loop.
    pub(super) after: bool,
}

pub(super) fn assignment<'s, 'a>(stmt: &'s Statement<'a>) -> Option<&'s AssignmentExpression<'a>> {
    let Statement::ExpressionStatement(e) = stmt else {
        return None;
    };
    let Expression::AssignmentExpression(a) = unwrap_ast(&e.expression) else {
        return None;
    };
    (a.operator == AssignmentOperator::Assign).then_some(a)
}

// Every place `name` is read, and whether the loop declares it.
#[derive(Default)]
struct Spelled<'n> {
    name: &'n str,
    reads: Vec<u32>,
    declared: bool,
}

impl<'a> Visit<'a> for Spelled<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if id.name == self.name {
            self.reads.push(id.span.start);
        }
    }
    fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
        self.declared |= id.name == self.name;
    }
}

fn spelled<'n>(stmt: &Statement<'_>, name: &'n str) -> Spelled<'n> {
    let mut found = Spelled {
        name,
        ..Spelled::default()
    };
    found.visit_statement(stmt);
    found
}

impl Scan<'_, '_, '_> {
    // Some route reaches the next chunk without keeping the leftovers.
    pub(super) fn lost(&self, outer: &Statement<'_>, a: &AssignmentExpression<'_>) -> bool {
        let names = |id: &str| id == self.pending || Some(id) == self.response;
        if !transfers(&a.right, &names) {
            return false;
        }
        let Some(body) = super::helpers::loop_body(outer) else {
            return false;
        };
        // A field is not tracked.
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &a.left else {
            return false;
        };
        let name = id.name.as_str();
        if names(name) || spelled(outer, name).declared || mentions_id(&a.right, name) {
            return false;
        }
        let start = a.span.start as usize;
        if holds(body, self.retry_start, start, name, &a.right) || tested(body, a.span, name) {
            return false;
        }
        let fed = flow(body, self.retry_start, name).of(self.pending);
        let probe = Probe {
            at: a.span,
            name,
            outer: outer.span(),
            fed,
            read_before: spelled(outer, name)
                .reads
                .iter()
                .any(|at| (*at as usize) < self.retry_start),
            after: fed == Carry::Yes || self.guarded(body, a.span),
        };
        matches!(self.walk(Some(&probe)).1, Some(Path::Discard))
    }

    // Written only while chunks have leftovers, so a later success keeps it.
    fn guarded(&self, body: &Statement<'_>, at: Span) -> bool {
        let mut guards = Guards {
            scan: (self.pending, self.response, self.retry_start),
            at,
            found: false,
        };
        guards.visit_statement(body);
        guards.found
    }
}

struct Guards<'s> {
    scan: (&'s str, Option<&'s str>, usize),
    at: Span,
    found: bool,
}

impl Guards<'_> {
    fn tests(&self, e: &Expression<'_>) -> bool {
        super::helpers::mentions_id(e, self.scan.0)
            || self
                .scan
                .1
                .is_some_and(|r| super::helpers::mentions_id(e, r))
    }
}

impl<'a> Visit<'a> for Guards<'_> {
    // The retry loop's own empty check guards nothing after it.
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        if stmt.span().start as usize != self.scan.2 {
            walk::walk_statement(self, stmt);
        }
    }
    fn visit_if_statement(&mut self, i: &oxc_ast::ast::IfStatement<'a>) {
        let around = i.span.contains_inclusive(self.at);
        let earlier = i.span.end <= self.at.start && i.span.start as usize > self.scan.2;
        if (around || (earlier && leaves(&i.consequent))) && self.tests(&i.test) {
            self.found = true;
        }
        walk::walk_if_statement(self, i);
    }
}

fn leaves(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::BlockStatement(b) => b.body.last().is_some_and(leaves),
        Statement::BreakStatement(_)
        | Statement::ContinueStatement(_)
        | Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_) => true,
        _ => false,
    }
}

// `if (last === undefined) last = pending` keeps the first chunk.
fn tested(body: &Statement<'_>, at: Span, name: &str) -> bool {
    struct Tested<'n>(Span, &'n str, bool);
    impl<'a> Visit<'a> for Tested<'_> {
        fn visit_if_statement(&mut self, i: &oxc_ast::ast::IfStatement<'a>) {
            self.2 |=
                i.span.contains_inclusive(self.0) && super::helpers::mentions_id(&i.test, self.1);
            walk::walk_if_statement(self, i);
        }
    }
    let mut tested = Tested(at, name, false);
    tested.visit_statement(body);
    tested.2
}
