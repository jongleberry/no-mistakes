use super::delay::{counter, while_counter};
use crate::ts::literals::unwrap_ast;
use crate::{
    flow_index::{Binding, FlowIndex},
    native_retry::{after, branches, Path},
};
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    // Keep enclosing continuations separate from the loop body. Reaching a
    // lexical block boundary does not by itself discard the request.
    pub(super) fn record_tails<'a, 'b>(
        &mut self,
        body: &'b [Statement<'a>],
        outer: &mut Vec<&'b [Statement<'a>]>,
    ) {
        for (i, stmt) in body.iter().enumerate() {
            outer.push(&body[i + 1..]);
            self.record_nested(stmt, outer, body[..i].last());
            outer.pop();
        }
    }

    fn record_nested<'a, 'b>(
        &mut self,
        stmt: &'b Statement<'a>,
        outer: &mut Vec<&'b [Statement<'a>]>,
        prior: Option<&Statement<'_>>,
    ) {
        let (start, body, counter) = match stmt {
            Statement::ForStatement(f) => (f.span.start, &f.body, counter(f)),
            Statement::WhileStatement(w) => (w.span.start, &w.body, while_counter(prior, &w.test)),
            Statement::DoWhileStatement(w) => {
                (w.span.start, &w.body, while_counter(prior, &w.test))
            }
            Statement::LabeledStatement(l) => return self.record_nested(&l.body, outer, prior),
            Statement::BlockStatement(b) => return self.record_tails(&b.body, outer),
            Statement::IfStatement(i) => {
                self.record_nested(&i.consequent, outer, None);
                if let Some(a) = &i.alternate {
                    self.record_nested(a, outer, None);
                }
                return;
            }
            Statement::TryStatement(t) => {
                if let Some(b) = &t.finalizer {
                    self.record_tails(&b.body, outer);
                    outer.push(&b.body);
                }
                self.record_tails(&t.block.body, outer);
                if let Some(c) = &t.handler {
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
        let mut uses = Uses {
            pending: &request.0,
            response,
            found: false,
        };
        let mut path = outer
            .iter()
            .rev()
            .flat_map(|tail| tail.iter())
            .find_map(|s| uses.statement(self, s))
            .unwrap_or(Path::Discard);
        if matches!(path, Path::Return | Path::Checked) && self.unknown_delay(body, counter) {
            path = Path::Delay;
        }
        if let Some(scope) = self.loops.get_mut(&(start as usize)) {
            scope.exhaustion = Some((request, path));
        }
    }
}

struct Uses<'a> {
    pending: &'a str,
    response: Option<&'a str>,
    found: bool,
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.found |= id.name == self.pending || Some(id.name.as_str()) == self.response;
    }
}

impl Uses<'_> {
    fn statement(&mut self, flow: &FlowIndex, stmt: &Statement<'_>) -> Option<Path> {
        match stmt {
            Statement::ThrowStatement(_) => return Some(Path::Checked),
            Statement::BlockStatement(b) => {
                return b.body.iter().find_map(|s| self.statement(flow, s))
            }
            Statement::IfStatement(i) => {
                if nonempty(flow, &i.test, self.pending) {
                    return self.statement(flow, &i.consequent).or(Some(Path::Preserve));
                }
                self.found = false;
                self.visit_expression(&i.test);
                if self.found {
                    return Some(Path::Preserve);
                }
                return branches(
                    self.statement(flow, &i.consequent),
                    i.alternate.as_ref().and_then(|a| self.statement(flow, a)),
                );
            }
            Statement::ReturnStatement(r) if matches!(r.argument.as_ref().map(unwrap_ast), Some(Expression::Identifier(v)) if v.name == self.pending || Some(v.name.as_str()) == self.response) => {
                return Some(Path::Return)
            }
            _ => {}
        }
        self.found = false;
        self.visit_statement(stmt);
        after(self.found, matches!(stmt, Statement::ReturnStatement(_)))
    }
}

fn nonempty(flow: &FlowIndex, test: &Expression<'_>, id: &str) -> bool {
    use oxc_syntax::operator::{BinaryOperator, LogicalOperator};
    match unwrap_ast(test) {
        Expression::Identifier(v) => v.name == id,
        Expression::LogicalExpression(e) if e.operator == LogicalOperator::And => {
            nonempty(flow, &e.left, id) && nonempty(flow, &e.right, id)
        }
        Expression::BinaryExpression(e)
            if e.operator == BinaryOperator::GreaterThan
                && matches!(&e.right,Expression::NumericLiteral(n) if n.value==0.) =>
        {
            matches!(unwrap_ast(&e.left), Expression::StaticMemberExpression(_))
                && nonempty(flow, &e.left, id)
        }
        Expression::StaticMemberExpression(m) if m.property.name == "length" => {
            matches!(unwrap_ast(&m.object), Expression::CallExpression(c)
                if matches!(unwrap_ast(&c.callee),Expression::StaticMemberExpression(keys)
                    if keys.property.name=="keys" && flow.timers.global(&keys.object,"Object"))
                && matches!(c.arguments.as_slice(),[arg] if arg.as_expression().is_some_and(|e|e.is_specific_id(id))))
        }
        _ => false,
    }
}
