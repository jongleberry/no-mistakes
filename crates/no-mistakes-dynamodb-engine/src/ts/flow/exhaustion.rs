use crate::ts::literals::unwrap_ast;
use crate::{
    flow_index::{Binding, FlowIndex},
    native_retry::Path,
};
use oxc_ast::ast::{Expression, Statement};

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
            Statement::ForStatement(f) => (f.span.start, &f.body, super::delay::counter(f)),
            Statement::WhileStatement(w) => (
                w.span.start,
                &w.body,
                super::delay::while_counter(prior, &w.test),
            ),
            Statement::DoWhileStatement(w) => (
                w.span.start,
                &w.body,
                super::delay::while_counter(prior, &w.test),
            ),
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
        let Some(scope) = self.loops.get(&(start as usize)) else {
            return;
        };
        if !scope.bounded {
            return;
        }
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
        if candidates.next().is_some() {
            return;
        }
        let mut responses =
            scope
                .copies
                .iter()
                .filter_map(|(r, v)| match (v, scope.copies.get(&request)) {
                    (Binding::Call(a), Some(Binding::Subset(b, _)))
                        if a == b && self.request(&r.0) == *r =>
                    {
                        Some(r.0.as_str())
                    }
                    _ => None,
                });
        let response = responses.next();
        let ambiguous = responses.next().is_some();
        if ambiguous {
            return;
        }
        let mut path = Path::Discard;
        for tail in outer.iter().rev() {
            if let Some(found) = exhaustion(self, tail, &request.0, response) {
                path = found;
                break;
            }
        }
        if !matches!(path, Path::Discard) && self.unknown_delay(body, counter) {
            path = Path::Uncertain;
        }
        if let Some(scope) = self.loops.get_mut(&(start as usize)) {
            scope.exhaustion = Some((request, path));
        }
    }
}

fn exhaustion(
    flow: &FlowIndex,
    tail: &[Statement<'_>],
    id: &str,
    response: Option<&str>,
) -> Option<Path> {
    for stmt in tail {
        match stmt {
            Statement::ReturnStatement(r) => {
                return Some(match r.argument.as_ref().map(unwrap_ast) {
                    Some(Expression::Identifier(v))
                        if v.name == id || Some(v.name.as_str()) == response =>
                    {
                        Path::Return
                    }
                    None | Some(Expression::NullLiteral(_)) => Path::Discard,
                    Some(Expression::CallExpression(_)) => Path::Uncertain,
                    _ => Path::Preserve,
                })
            }
            Statement::ThrowStatement(_) => return Some(Path::Checked),
            Statement::IfStatement(i) if nonempty(flow, &i.test, id) => {
                let body = match &i.consequent {
                    Statement::BlockStatement(b) => b.body.as_slice(),
                    s => std::slice::from_ref(s),
                };
                return Some(match body {
                    [Statement::ThrowStatement(_)] => Path::Checked,
                    [Statement::ReturnStatement(_)] => exhaustion(flow, body, id, response)?,
                    _ => Path::Uncertain,
                });
            }
            Statement::VariableDeclaration(d)
                if d.declarations
                    .iter()
                    .all(|v| v.init.as_ref().is_some_and(|e| e.is_literal())) => {}
            Statement::ExpressionStatement(e) if matches!(unwrap_ast(&e.expression),Expression::CallExpression(c) if c.arguments.iter().any(|a| matches!(a.as_expression(),Some(Expression::Identifier(v)) if v.name == id || Some(v.name.as_str()) == response))) => {
                return Some(Path::Uncertain)
            }
            _ => return Some(Path::Preserve),
        }
    }
    None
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
            let Expression::CallExpression(c) = unwrap_ast(&m.object) else {
                return false;
            };
            let Expression::StaticMemberExpression(keys) = unwrap_ast(&c.callee) else {
                return false;
            };
            keys.property.name == "keys"
                && matches!(&keys.object,Expression::Identifier(i) if i.name=="Object" && flow.timers.declaration(i).is_none())
                && matches!(c.arguments.as_slice(),[arg] if matches!(arg.as_expression(),Some(Expression::Identifier(i)) if i.name==id))
        }
        _ => false,
    }
}
