//! Every use of a function value needs an explanation. Record values consumed
//! by a known construct before walking its children. Any other use in a
//! reachable body can invoke the value, including JSX render props and children.
use super::Timing;
use oxc_ast::ast::{
    Argument, Expression, JSXAttribute, JSXAttributeValue, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::{GetSpan, Span};

impl<'a> Timing<'a> {
    pub(super) fn handled(&mut self, value: &Expression<'_>) {
        self.handled.insert(value.get_inner_expression().span());
    }

    pub(super) fn event(&mut self, attr: &JSXAttribute<'_>) {
        if attr.name.get_identifier().name.starts_with("on") {
            if let Some(JSXAttributeValue::ExpressionContainer(container)) = &attr.value {
                if let Some(value) = container.expression.as_expression() {
                    self.events.insert(value.get_inner_expression().span());
                    self.handled(value);
                }
            }
        }
    }

    pub(super) fn object(&mut self, object: &'a ObjectExpression<'a>) {
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(property) = property {
                if let Some(key) = property.key.static_name() {
                    if let Some(name) = key.as_str() {
                        self.handled(&property.value);
                        self.members
                            .entry(object.span)
                            .or_default()
                            .insert(name.to_string(), &property.value);
                    }
                }
            }
        }
    }

    pub(super) fn usage(&mut self, value: &'a Expression<'a>) {
        let Some(owner) = self.owner else { return };
        if let Expression::StaticMemberExpression(member) = value {
            self.handled(&member.object);
        }
        if matches!(
            value,
            Expression::Identifier(_)
                | Expression::ArrowFunctionExpression(_)
                | Expression::FunctionExpression(_)
                | Expression::ObjectExpression(_)
                | Expression::StaticMemberExpression(_)
        ) && !self.handled.contains(&value.span())
        {
            self.unknown.entry(owner).or_default().push(value);
        }
    }

    pub(super) fn returned(&mut self, owner: Span, value: &'a Expression<'a>) {
        self.handled(value);
        self.returns.entry(owner).or_default().push(value);
    }

    pub(super) fn declare(&mut self, name: &'a str, init: &'a Expression<'a>) {
        let init = init.get_inner_expression();
        let value = match init {
            Expression::CallExpression(call)
                if crate::react_traits::analyze::components::react_callee_name(&call.callee)
                    == Some("useCallback") =>
            {
                call.arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .map(Expression::get_inner_expression)
                    .unwrap_or(init)
            }
            _ => init,
        };
        if let Some(&block) = self
            .blocks
            .last()
            .filter(|block| self.owner.is_some_and(|o| o.contains_inclusive(**block)))
        {
            self.handled(value);
            self.locals.push((block, name, value.span()));
            self.initializers.insert(value.span(), value);
        } else {
            self.bind(name, value);
        }
    }

    pub(super) fn bind(&mut self, name: &'a str, value: &'a Expression<'a>) {
        let value = value.get_inner_expression();
        self.handled(value);
        self.initializers.insert(value.span(), value);
        if let Some(old) = self.bindings.insert((self.owner, name), value.span()) {
            self.ambiguous.entry(value.span()).or_default().push(old);
        }
    }
}
