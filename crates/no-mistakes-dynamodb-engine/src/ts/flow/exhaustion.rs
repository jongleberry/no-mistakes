mod exits;

use crate::flow_index::{Binding, FlowIndex};
use crate::native_retry::Path;
use oxc_ast::ast::Statement;

pub(super) enum Tail<'a, 'b> {
    Body(&'b [Statement<'a>]),
    Finally(&'b [Statement<'a>]),
    Catch(&'b [Statement<'a>]),
    Loop {
        stmt: &'b Statement<'a>,
        label: Option<&'a str>,
    },
    Switch {
        label: Option<&'a str>,
    },
}

impl FlowIndex {
    // Keep enclosing continuations separate from the loop body. Reaching a
    // lexical block boundary does not by itself discard the request.
    pub(super) fn record_tails<'a, 'b>(
        &mut self,
        body: &'b [Statement<'a>],
        outer: &mut Vec<Tail<'a, 'b>>,
    ) {
        for (i, stmt) in body.iter().enumerate() {
            outer.push(Tail::Body(&body[i + 1..]));
            self.record_nested(stmt, outer, None);
            outer.pop();
        }
    }

    fn record_nested<'a, 'b>(
        &mut self,
        stmt: &'b Statement<'a>,
        outer: &mut Vec<Tail<'a, 'b>>,
        label: Option<&'a str>,
    ) {
        match stmt {
            Statement::LabeledStatement(l) => {
                self.record_nested(&l.body, outer, Some(l.label.name.as_str()));
            }
            Statement::BlockStatement(b) => self.record_tails(&b.body, outer),
            Statement::IfStatement(i) => {
                self.record_nested(&i.consequent, outer, None);
                if let Some(a) = &i.alternate {
                    self.record_nested(a, outer, None);
                }
            }
            Statement::SwitchStatement(s) => {
                outer.push(Tail::Switch { label });
                for case in &s.cases {
                    self.record_tails(&case.consequent, outer);
                }
                outer.pop();
            }
            Statement::TryStatement(t) => {
                if let Some(b) = &t.finalizer {
                    self.record_tails(&b.body, outer);
                    outer.push(Tail::Finally(&b.body));
                }
                if let Some(c) = &t.handler {
                    outer.push(Tail::Catch(&c.body.body));
                }
                self.record_tails(&t.block.body, outer);
                if let Some(c) = &t.handler {
                    outer.pop();
                    self.record_tails(&c.body.body, outer);
                }
                if t.finalizer.is_some() {
                    outer.pop();
                }
            }
            Statement::ForStatement(f) => {
                if !self.record_retry_loop(f.span.start, outer) {
                    outer.push(Tail::Loop { stmt, label });
                    self.record_nested(&f.body, outer, None);
                    outer.pop();
                }
            }
            Statement::WhileStatement(w) => {
                if !self.record_retry_loop(w.span.start, outer) {
                    outer.push(Tail::Loop { stmt, label });
                    self.record_nested(&w.body, outer, None);
                    outer.pop();
                }
            }
            Statement::DoWhileStatement(w) => {
                if !self.record_retry_loop(w.span.start, outer) {
                    outer.push(Tail::Loop { stmt, label });
                    self.record_nested(&w.body, outer, None);
                    outer.pop();
                }
            }
            Statement::ForOfStatement(f) => {
                outer.push(Tail::Loop { stmt, label });
                self.record_nested(&f.body, outer, None);
                outer.pop();
            }
            Statement::ForInStatement(f) => {
                outer.push(Tail::Loop { stmt, label });
                self.record_nested(&f.body, outer, None);
                outer.pop();
            }
            _ => {}
        }
    }

    fn record_retry_loop(&mut self, start: u32, outer: &[Tail<'_, '_>]) -> bool {
        let Some(scope) = self.loops.get(&(start as usize)).filter(|l| l.bounded) else {
            return false;
        };
        let mut candidates = scope.writes.keys().filter(|r| {
            matches!(scope.copies.get(*r), Some(Binding::Subset(..)))
                || scope
                    .counted_update
                    .as_ref()
                    .is_some_and(|u| u.request == **r)
        });
        let Some(request) = candidates.next().cloned() else {
            return false;
        };
        let outer_frames = &self.declarations[..self.function_base];
        let captured = outer_frames
            .iter()
            .any(|frame| frame.get(&request.0) == request.1.as_ref() && request.1.is_some());
        if candidates.next().is_some() || captured {
            return true;
        }
        let subset = scope.copies.get(&request);
        let mut responses = scope.copies.iter().filter_map(|(r, v)| {
            let (Binding::Call(a), Some(Binding::Subset(b, _))) = (v, subset) else {
                return None;
            };
            (a == b && (self.request(&r.0) == *r || r.1.is_some_and(|decl| decl < start as usize)))
                .then_some(r.0.as_str())
        });
        let response = responses.next();
        if responses.next().is_some() {
            return true;
        }
        let path = exits::finish(self, &request.0, request.1, response, start as usize, outer);
        if let Some(scope) = self.loops.get_mut(&(start as usize)) {
            scope.discarded_request = matches!(path, Path::Discard).then_some(request);
        }
        true
    }
}
