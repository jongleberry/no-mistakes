use super::Syntax;
use crate::playwright_urls::callee::{helper_path, navigation_helper, NavigationHelper};
use crate::test_flow::{LowerError, NavigationCall, Value};
use oxc_ast::ast::{CallExpression, Expression};

impl Syntax<'_, '_> {
    pub(super) fn lower_invocation(
        &self,
        call: &CallExpression<'_>,
        awaited: bool,
    ) -> Result<Value, LowerError> {
        let callee = self.value(&call.callee)?;
        let args = self.arguments(&call.arguments)?;
        let Some((helper, page_receiver)) = self.declared_helper(&call.callee) else {
            return Ok(Value::Call(Box::new(callee), args, awaited));
        };
        Ok(Value::Navigation(Box::new(NavigationCall {
            name: helper.name.into(),
            receiver: match callee {
                Value::Member(owner, _) => *owner,
                _ => Value::Other,
            },
            page_receiver,
            args,
            destination: helper.destination,
            awaited,
        })))
    }

    fn declared_helper(&self, expression: &Expression<'_>) -> Option<(NavigationHelper<'_>, bool)> {
        if self.navigation_helpers.is_empty() {
            return None;
        }
        let path = helper_path(expression)?;
        let helper = navigation_helper(&path, self.navigation_helpers)?;
        // A locally bound receiver may itself be the page. Require that proof
        // at evaluation, so a shadowed namespace cannot claim a page argument.
        let local = !self.external_root(expression);
        if local
            && !matches!(
                expression.get_inner_expression(),
                Expression::StaticMemberExpression(_)
            )
        {
            return None;
        }
        Some((helper, local))
    }

    fn external_root(&self, expression: &Expression<'_>) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                self.symbol(id)
                    .is_some_and(|id| self.imports.contains_key(&id))
                    || super::callback::is_unshadowed_global(id, self.semantic)
            }
            Expression::StaticMemberExpression(member) => self.external_root(&member.object),
            _ => false,
        }
    }
}
