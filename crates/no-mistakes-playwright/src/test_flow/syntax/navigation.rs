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
        let args = match self.url_predicate(&callee, call).filter(|_| awaited) {
            Some(predicate) => vec![predicate],
            None => self.arguments(&call.arguments)?,
        };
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

impl Syntax<'_, '_> {
    // Only replace the callback argument. Ordinary call evaluation still
    // checks the import, the page and the assertion's position in the flow.
    fn url_predicate(&self, callee: &Value, call: &CallExpression<'_>) -> Option<Value> {
        use oxc_ast::ast::{Argument, BindingPattern};
        use oxc_syntax::operator::BinaryOperator;

        let Value::Member(owner, method) = callee else {
            return None;
        };
        // A configured navigation helper can share the assertion import's
        // local name. Both representations still require a resolved expect.
        let (expect, args) = match owner.as_ref() {
            Value::Call(callee, args, false) => (callee.as_ref(), args),
            Value::Navigation(call) if !call.awaited => (&call.callee, &call.args),
            _ => return None,
        };
        let (Value::Import(import), [Value::Binding(page)]) = (expect, args.as_slice()) else {
            return None;
        };
        let [Argument::ArrowFunctionExpression(arrow)] = call.arguments.as_slice() else {
            return None;
        };
        let [param] = arrow.params.items.as_slice() else {
            return None;
        };
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return None;
        };
        if method != "toHaveURL"
            || arrow.r#async
            || arrow.params.rest.is_some()
            || param.initializer.is_some()
        {
            return None;
        }
        let Expression::BinaryExpression(test) = arrow.body.as_expression()?.get_inner_expression()
        else {
            return None;
        };
        if test.operator != BinaryOperator::StrictEquality
            || !matches!(
                &test.right,
                Expression::StringLiteral(_) | Expression::NullLiteral(_)
            ) && !matches!(&test.right, Expression::Identifier(value) if self.symbol(value).is_some())
        {
            return None;
        }
        let Expression::CallExpression(get) = &test.left else {
            return None;
        };
        let Expression::StaticMemberExpression(method) = &get.callee else {
            return None;
        };
        let Expression::StaticMemberExpression(params) = &method.object else {
            return None;
        };
        let Expression::Identifier(url) = &params.object else {
            return None;
        };
        (self.symbol(url)? == id.symbol_id.get()?
            && params.property.name == "searchParams"
            && method.property.name == "get"
            && !get.optional
            && !params.optional
            && !method.optional
            && matches!(get.arguments.as_slice(), [Argument::StringLiteral(_)]))
        .then(|| Value::UrlPredicate(*page, import.clone()))
    }
}
