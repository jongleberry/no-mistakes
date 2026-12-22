use crate::{flow_index::FlowIndex, ts::literals::unwrap_ast};
use oxc_ast::ast::{Expression, ForStatement, ForStatementInit, Statement};
use oxc_syntax::operator::{BinaryOperator, UpdateOperator};

pub(super) fn counter(stmt: &ForStatement<'_>) -> Option<u32> {
    let ForStatementInit::VariableDeclaration(decl) = stmt.init.as_ref()? else {
        return None;
    };
    let [init] = decl.declarations.as_slice() else {
        return None;
    };
    let id = init.id.get_binding_identifier()?;
    (matches!(&init.init,Some(Expression::NumericLiteral(n)) if n.value==0.) &&
        matches!(&stmt.update,Some(Expression::UpdateExpression(u)) if u.argument.get_identifier_name()==Some(id.name.as_str()) && u.operator==UpdateOperator::Increment)).then_some(id.span.start)
}

impl FlowIndex {
    pub(super) fn unknown_delay(&self, stmt: &Statement<'_>, counter: Option<u32>) -> bool {
        let Statement::BlockStatement(body) = stmt else {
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
                .is_some_and(|a| self.sign(a, counter) == Some(true))
        })
    }

    fn sign(&self, e: &Expression<'_>, counter: Option<u32>) -> Option<bool> {
        match unwrap_ast(e) {
            Expression::NumericLiteral(n) if n.value.is_finite() && n.value >= 0. => {
                Some(n.value > 0.)
            }
            Expression::Identifier(i)
                if counter.is_some() && self.timers.declaration(i) == counter =>
            {
                Some(false)
            }
            Expression::BinaryExpression(b) => match b.operator {
                BinaryOperator::Exponential
                    if matches!(unwrap_ast(&b.left),Expression::NumericLiteral(n) if n.value==2.)
                        && self.sign(&b.right, counter).is_some() =>
                {
                    Some(true)
                }
                BinaryOperator::Addition | BinaryOperator::Multiplication => {
                    crate::native_retry::combine(
                        self.sign(&b.left, counter),
                        self.sign(&b.right, counter),
                        b.operator == BinaryOperator::Multiplication,
                    )
                }
                _ => None,
            },
            Expression::CallExpression(c) if c.arguments.is_empty() => {
                let Expression::StaticMemberExpression(m) = unwrap_ast(&c.callee) else {
                    return None;
                };
                (m.property.name=="random" && matches!(&m.object,Expression::Identifier(i) if i.name=="Math" && self.timers.declaration(i).is_none())).then_some(false)
            }
            _ => None,
        }
    }
}

pub(super) fn while_counter(prior: Option<&Statement<'_>>, test: &Expression<'_>) -> Option<u32> {
    let Statement::VariableDeclaration(decl) = prior? else {
        return None;
    };
    let [init] = decl.declarations.as_slice() else {
        return None;
    };
    let id = init.id.get_binding_identifier()?;
    let Expression::BinaryExpression(limit) = unwrap_ast(test) else {
        return None;
    };
    let Expression::UpdateExpression(step) = unwrap_ast(&limit.left) else {
        return None;
    };
    (matches!(&init.init,Some(Expression::NumericLiteral(n)) if n.value==0.)
        && step.operator == UpdateOperator::Increment
        && step.argument.get_identifier_name() == Some(id.name.as_str()))
    .then_some(id.span.start)
}
