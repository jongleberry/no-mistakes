//! Reads the shape of a value by following the code of one module.
use super::body::Body;
use super::shape::{Scope, Shape, Value};
use crate::react_traits::analyze::components::{is_class_component, is_component_name};
use oxc_ast::ast::{
    CallExpression, Class, ClassElement, Expression, FormalParameters, Function, LogicalOperator,
};
use std::cell::Cell;

/// Limits the work for code that calls itself or branches a lot.
const STEPS: u32 = 400;

#[derive(Default)]
pub(super) struct Reader {
    steps: Cell<u32>,
}

impl Reader {
    /// Reads one value with the full number of steps.
    pub(super) fn read<'b, 'a>(&self, value: Value<'b, 'a>, scope: &Scope<'_, 'b, 'a>) -> Shape {
        self.steps.set(STEPS);
        self.value(value, scope)
    }

    fn value<'b, 'a>(&self, value: Value<'b, 'a>, scope: &Scope<'_, 'b, 'a>) -> Shape {
        match value {
            Value::Expression(value) => self.expression(value, scope),
            Value::Function(function) => self.function(function, scope),
            Value::Class(class) => class_shape(class),
            Value::Unread => Shape::Unknown,
        }
    }

    fn expression<'b, 'a>(&self, value: &'b Expression<'a>, scope: &Scope<'_, 'b, 'a>) -> Shape {
        let Some(steps) = self.steps.get().checked_sub(1) else {
            return Shape::Unknown;
        };
        self.steps.set(steps);
        match value.get_inner_expression() {
            Expression::JSXElement(_) | Expression::JSXFragment(_) => Shape::Element,
            Expression::NullLiteral(_) => Shape::Nothing,
            Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::NewExpression(_)
            | Expression::BinaryExpression(_)
            | Expression::UnaryExpression(_) => Shape::Other,
            Expression::ArrowFunctionExpression(arrow) => {
                let mut body = Body::default();
                match arrow.get_expression() {
                    Some(value) => body.returned.push(Some(value)),
                    None => arrow
                        .get_function_body()
                        .into_iter()
                        .for_each(|block| body.read_all(&block.statements)),
                }
                self.result(&arrow.params, body, arrow.r#async, scope)
            }
            Expression::FunctionExpression(function) => self.function(function, scope),
            Expression::ClassExpression(class) => class_shape(class),
            Expression::CallExpression(call) => self.call(call, scope),
            Expression::ConditionalExpression(it) => self
                .expression(&it.consequent, scope)
                .or(self.expression(&it.alternate, scope)),
            Expression::LogicalExpression(it) if it.operator == LogicalOperator::And => {
                self.expression(&it.right, scope)
            }
            Expression::LogicalExpression(it) => self
                .expression(&it.left, scope)
                .or(self.expression(&it.right, scope)),
            Expression::Identifier(id) => self.name(id.name.as_str(), scope),
            _ => Shape::Unknown,
        }
    }

    fn name(&self, name: &str, scope: &Scope<'_, '_, '_>) -> Shape {
        let Some((value, declared_in)) = scope.resolve(name) else {
            return if name == "undefined" {
                Shape::Nothing
            } else {
                Shape::Unknown
            };
        };
        let shape = self.value(value, declared_in);
        // Inside a wrapper, a capitalized function is the component that it
        // returns, also when its output is only `props.children`.
        let function = match value {
            Value::Function(_) => true,
            Value::Expression(value) => matches!(
                value.get_inner_expression(),
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            ),
            _ => false,
        };
        if shape == Shape::Unknown && function && declared_in.is_nested() && is_component_name(name)
        {
            return Shape::Component(0);
        }
        shape
    }

    fn call<'b, 'a>(&self, call: &'b CallExpression<'a>, scope: &Scope<'_, 'b, 'a>) -> Shape {
        let callee = call.callee.get_inner_expression();
        if is_react_wrapper(callee) {
            return Shape::Component(0);
        }
        match react_name(callee) {
            Some("createElement") => return Shape::Element,
            Some(name @ "createContext") if scope.resolve(name).is_none() => return Shape::Other,
            _ => {}
        }
        if callee.is_specific_member_access("Object", "assign") {
            let target = call.arguments.first().and_then(|it| it.as_expression());
            return target.map_or(Shape::Unknown, |it| self.expression(it, scope));
        }
        self.expression(callee, scope).called()
    }

    fn function<'b, 'a>(&self, function: &'b Function<'a>, scope: &Scope<'_, 'b, 'a>) -> Shape {
        let Some(block) = function.body.as_ref().filter(|_| !function.generator) else {
            return Shape::Unknown;
        };
        let mut body = Body::default();
        body.read_all(&block.statements);
        let shape = self.result(&function.params, body, function.r#async, scope);
        // `return function WithAuth(props) { ... }` names the component itself.
        let named = function
            .id
            .as_ref()
            .is_some_and(|id| is_component_name(id.name.as_str()));
        if shape == Shape::Unknown && named && function.is_expression() {
            return Shape::Component(0);
        }
        shape
    }

    fn result<'b, 'a>(
        &self,
        params: &'b FormalParameters<'a>,
        mut body: Body<'b, 'a>,
        promise: bool,
        outer: &Scope<'_, 'b, 'a>,
    ) -> Shape {
        for id in params
            .iter_bindings()
            .flat_map(|it| it.get_binding_identifiers())
        {
            body.insert(id.name.as_str(), Value::Unread);
        }
        let returned = std::mem::take(&mut body.returned);
        let scope = outer.nested(body.values);
        let shape = returned
            .into_iter()
            .map(|value| value.map_or(Shape::Nothing, |value| self.expression(value, &scope)))
            .fold(Shape::Nothing, Shape::or);
        match shape {
            // A server component is `async` too.
            Shape::Element => Shape::Component(0),
            Shape::Component(_) if promise => Shape::Unknown,
            Shape::Component(calls) => Shape::Component(calls + 1),
            Shape::Nothing | Shape::Other => Shape::Other,
            Shape::Unknown => Shape::Unknown,
        }
    }
}

fn class_shape(class: &Class<'_>) -> Shape {
    let renders = class.body.body.iter().any(|member| {
        matches!(member, ClassElement::MethodDefinition(it) if it.key.is_specific_static_name("render"))
    });
    match class.heritage_expression() {
        _ if is_class_component(class) => Shape::Component(0),
        Some(_) if renders => Shape::Component(0),
        Some(_) => Shape::Unknown,
        None => Shape::Other,
    }
}

/// `memo`, `React.memo`: the calls that component facts already read.
pub(super) fn is_react_wrapper(callee: &Expression<'_>) -> bool {
    matches!(
        react_name(callee),
        Some("memo" | "forwardRef" | "lazy" | "dynamic")
    )
}

fn react_name<'e>(callee: &'e Expression<'_>) -> Option<&'e str> {
    match callee {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) if matches!(&member.object, Expression::Identifier(it) if it.name == "React") => {
            Some(member.property.name.as_str())
        }
        _ => None,
    }
}
