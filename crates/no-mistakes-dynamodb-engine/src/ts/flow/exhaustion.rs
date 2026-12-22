use crate::ts::literals::unwrap_ast;
use crate::{
    flow_index::{Binding, FlowIndex},
    native_retry::Path,
};
use oxc_ast::ast::{Expression, ForStatement, Statement};

impl FlowIndex {
    pub(super) fn record_exhaustion(&mut self, f: &ForStatement<'_>, tail: &[Statement<'_>]) {
        let Some(scope) = self.loops.get(&(f.span.start as usize)) else {
            return;
        };
        if !scope.bounded {
            return;
        }
        let mut candidates = scope.writes.keys().filter(|r| {
            self.request(&r.0) == **r && !matches!(scope.copies.get(*r), Some(Binding::Call(_)))
        });
        let Some(request) = candidates.next().cloned() else {
            return;
        };
        if candidates.next().is_some() {
            return;
        }
        let response =
            scope
                .copies
                .iter()
                .find_map(|(r, v)| match (v, scope.copies.get(&request)) {
                    (Binding::Call(a), Some(Binding::Subset(b, _)))
                        if a == b && self.request(&r.0) == *r =>
                    {
                        Some(r.0.as_str())
                    }
                    _ => None,
                });
        let path = if self.unknown_delay(f) {
            Path::Uncertain
        } else {
            exhaustion(self, tail, &request.0, response)
        };
        if let Some(scope) = self.loops.get_mut(&(f.span.start as usize)) {
            scope.exhaustion = Some((request, path));
        }
    }
}

fn exhaustion(flow: &FlowIndex, tail: &[Statement<'_>], id: &str, response: Option<&str>) -> Path {
    for stmt in tail {
        match stmt {
            Statement::ReturnStatement(r) => {
                return match r.argument.as_ref().map(unwrap_ast) {
                    Some(Expression::Identifier(v))
                        if v.name == id || Some(v.name.as_str()) == response =>
                    {
                        Path::Return
                    }
                    None | Some(Expression::NullLiteral(_)) => Path::Discard,
                    _ => Path::Uncertain,
                }
            }
            Statement::IfStatement(i) if nonempty(flow, &i.test, id) => {
                let body = match &i.consequent {
                    Statement::BlockStatement(b) => b.body.as_slice(),
                    s => std::slice::from_ref(s),
                };
                return match body {
                    [Statement::ThrowStatement(_)] => Path::Checked,
                    [Statement::ReturnStatement(_)] => exhaustion(flow, body, id, response),
                    _ => Path::Uncertain,
                };
            }
            Statement::VariableDeclaration(d)
                if d.declarations
                    .iter()
                    .all(|v| v.init.as_ref().is_some_and(|e| e.is_literal())) => {}
            _ => return Path::Uncertain,
        }
    }
    Path::Discard
}

impl FlowIndex {
    fn unknown_delay(&self, f: &ForStatement<'_>) -> bool {
        let Statement::BlockStatement(body) = &f.body else {
            return true;
        };
        body.body.iter().any(|stmt| {
            let Statement::ExpressionStatement(e) = stmt else {
                return false;
            };
            if !self.timers.awaited(&e.expression) {
                return false;
            }
            let Expression::AwaitExpression(wait) = unwrap_ast(&e.expression) else {
                return true;
            };
            let arg = match unwrap_ast(&wait.argument) {
                Expression::CallExpression(c) => c.arguments.first(),
                Expression::NewExpression(c) => c
                    .arguments
                    .first()
                    .and_then(|a| a.as_expression())
                    .and_then(|a| {
                        let Expression::ArrowFunctionExpression(cb) = a else {
                            return None;
                        };
                        let Expression::CallExpression(call) = cb.body.as_expression()? else {
                            return None;
                        };
                        call.arguments.get(1)
                    }),
                _ => None,
            };
            !arg.and_then(|a| a.as_expression())
                .is_some_and(|a| self.positive(a, f))
        })
    }

    fn positive(&self, e: &Expression<'_>, f: &ForStatement<'_>) -> bool {
        use oxc_ast::ast::ForStatementInit;
        use oxc_syntax::operator::BinaryOperator;
        match unwrap_ast(e) {
            Expression::NumericLiteral(n) => n.value > 0. && n.value.is_finite(),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Exponential => {
                let Some(ForStatementInit::VariableDeclaration(d)) = &f.init else {
                    return false;
                };
                let [v] = d.declarations.as_slice() else {
                    return false;
                };
                let Some(id) = v.id.get_binding_identifier() else {
                    return false;
                };
                matches!(&b.left,Expression::NumericLiteral(n) if n.value==2.)
                    && matches!(&b.right,Expression::Identifier(i) if self.timers.declaration(i)==Some(id.span.start))
                    && matches!(&v.init,Some(Expression::NumericLiteral(n)) if n.value==0.)
                    && matches!(&f.update,Some(Expression::UpdateExpression(u)) if u.argument.get_identifier_name()==Some(id.name.as_str()) && u.operator==oxc_syntax::operator::UpdateOperator::Increment)
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                let Expression::CallExpression(c) = unwrap_ast(&b.right) else {
                    return false;
                };
                let Expression::StaticMemberExpression(m) = unwrap_ast(&c.callee) else {
                    return false;
                };
                c.arguments.is_empty()
                    && m.property.name == "random"
                    && matches!(&m.object,Expression::Identifier(i) if i.name=="Math" && self.timers.declaration(i).is_none())
                    && self.positive(&b.left, f)
            }
            _ => false,
        }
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
            nonempty(flow, &e.left, id)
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
