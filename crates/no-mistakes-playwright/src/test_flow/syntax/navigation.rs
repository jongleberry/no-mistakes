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
        let Some(helper) = self.declared_helper(&call.callee) else {
            return Ok(Value::Call(Box::new(callee), args, awaited));
        };
        Ok(Value::Navigation(Box::new(NavigationCall {
            name: helper.name.into(),
            callee,
            args,
            destination: helper.destination,
            awaited,
        })))
    }

    fn declared_helper(&self, expression: &Expression<'_>) -> Option<NavigationHelper<'_>> {
        if self.navigation_helpers.is_empty() {
            return None;
        }
        // A method suffix alone cannot identify a helper on a local
        // receiver. Keep native page calls, this and page objects on their
        // ordinary dispatch path, even when their names are configured.
        if !self.external_root(expression) {
            return None;
        }
        navigation_helper(&helper_path(expression)?, self.navigation_helpers)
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
