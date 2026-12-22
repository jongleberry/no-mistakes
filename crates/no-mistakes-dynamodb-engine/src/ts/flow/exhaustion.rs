mod exits;

use crate::flow_index::{Binding, FlowIndex};
use crate::native_retry::Path;
use oxc_ast::ast::Statement;

pub(super) enum Tail<'a, 'b> {
    Body(&'b [Statement<'a>]),
    Catch(&'b [Statement<'a>]),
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
            self.record_nested(stmt, outer);
            outer.pop();
        }
    }

    fn record_nested<'a, 'b>(&mut self, stmt: &'b Statement<'a>, outer: &mut Vec<Tail<'a, 'b>>) {
        let start = match stmt {
            Statement::ForStatement(f) => f.span.start,
            Statement::WhileStatement(w) => w.span.start,
            Statement::DoWhileStatement(w) => w.span.start,
            Statement::LabeledStatement(l) => return self.record_nested(&l.body, outer),
            Statement::BlockStatement(b) => return self.record_tails(&b.body, outer),
            Statement::IfStatement(i) => {
                self.record_nested(&i.consequent, outer);
                if let Some(a) = &i.alternate {
                    self.record_nested(a, outer);
                }
                return;
            }
            Statement::TryStatement(t) => {
                if let Some(b) = &t.finalizer {
                    self.record_tails(&b.body, outer);
                    outer.push(Tail::Body(&b.body));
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
                return;
            }
            _ => return,
        };
        let Some(scope) = self.loops.get(&(start as usize)).filter(|l| l.bounded) else {
            return;
        };
        let mut candidates = scope.writes.keys().filter(|r| {
            matches!(scope.copies.get(*r), Some(Binding::Subset(..)))
                || scope
                    .counted_update
                    .as_ref()
                    .is_some_and(|u| u.request == **r)
        });
        let Some(request) = candidates.next().cloned() else {
            return;
        };
        let outer_frames = &self.declarations[..self.function_base];
        let captured = outer_frames
            .iter()
            .any(|frame| frame.get(&request.0) == request.1.as_ref() && request.1.is_some());
        if candidates.next().is_some() || captured {
            return;
        }
        let subset = scope.copies.get(&request);
        let mut responses = scope.copies.iter().filter_map(|(r, v)| {
            let (Binding::Call(a), Some(Binding::Subset(b, _))) = (v, subset) else {
                return None;
            };
            (a == b && self.request(&r.0) == *r).then_some(r.0.as_str())
        });
        let response = responses.next();
        if responses.next().is_some() {
            return;
        }
        let path = exits::finish(self, &request.0, response, outer);
        if let Some(scope) = self.loops.get_mut(&(start as usize)) {
            scope.discarded_request = matches!(path, Path::Discard).then_some(request);
        }
    }
}
