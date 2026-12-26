//! What the called function and arguments of a call say.
use super::reader::Reader;
use super::shape::{Scope, Shape, Value};
use super::ArgumentCall;
use crate::fx::FxHashSet;
use crate::react_traits::analyze::components::is_component_name;
use oxc_ast::ast::{Argument, CallExpression, Expression};

/// `fields.map((field) => <th />)`, `Array.from(…, () => <Row />)`: the value is
/// an array, and the callback is no component of its own.
pub(super) fn is_list(call: &CallExpression<'_>) -> bool {
    let callee = call.callee.get_inner_expression();
    callee.is_specific_member_access("Array", "from")
        || matches!(callee, Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "map" | "flatMap"))
}

/// The called function as written, for messages.
pub(super) fn written(callee: &Expression<'_>) -> String {
    match callee {
        Expression::Identifier(id) => id.name.to_string(),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) => format!("{}.{}", object.name, member.property.name),
            _ => member.property.name.to_string(),
        },
        _ => "a call".to_string(),
    }
}

pub(super) fn undeclared_ref(expr: &Expression<'_>, scope: &Scope<'_, '_, '_>) -> Option<String> {
    match expr {
        Expression::Identifier(id) if scope.find(id.name.as_str()).is_none() => {
            Some(id.name.to_string())
        }
        Expression::StaticMemberExpression(member) if matches!(&member.object, Expression::Identifier(it) if scope.find(it.name.as_str()).is_none()) => {
            Some(written(expr))
        }
        _ => None,
    }
}

pub(super) struct ArgumentTarget<'a> {
    pub(super) component_argument: &'a mut bool,
    pub(super) undeclared_arguments: &'a mut Vec<String>,
    pub(super) argument_calls: &'a mut Vec<ArgumentCall>,
}

pub(super) fn arguments<'b, 'a>(
    reader: &Reader,
    scope: &Scope<'_, 'b, 'a>,
    call: &'b CallExpression<'a>,
    target: &mut ArgumentTarget<'_>,
    seen: &mut FxHashSet<&'b str>,
) {
    for arg in call.arguments.iter().filter_map(Argument::as_expression) {
        argument(reader, scope, arg, target, seen);
    }
}

fn argument<'b, 'a>(
    reader: &Reader,
    scope: &Scope<'_, 'b, 'a>,
    value: &'b Expression<'a>,
    target: &mut ArgumentTarget<'_>,
    seen: &mut FxHashSet<&'b str>,
) {
    let value = value.get_inner_expression();
    match reader.read(Value::Expression(value), scope) {
        Shape::Component(0) => {
            *target.component_argument = true;
            return;
        }
        Shape::Other | Shape::Nothing => return,
        _ => {}
    }
    match value {
        Expression::Identifier(id) => match scope.find(id.name.as_str()) {
            None if is_component_name(id.name.as_str()) => {
                target.undeclared_arguments.push(id.name.to_string());
            }
            Some(Value::Expression(init)) if seen.insert(id.name.as_str()) => {
                argument(reader, scope, init, target, seen);
            }
            _ => {}
        },
        Expression::StaticMemberExpression(member)
            if is_component_name(member.property.name.as_str())
                && matches!(&member.object, Expression::Identifier(it) if scope.find(it.name.as_str()).is_none()) =>
        {
            target.undeclared_arguments.push(written(value));
        }
        Expression::CallExpression(inner) if !is_list(inner) => {
            let mut arg_call = ArgumentCall {
                undeclared: None,
                calls: 0,
                component_argument: false,
                undeclared_arguments: Vec::new(),
                nested_calls: Vec::new(),
            };
            let mut nested = ArgumentTarget {
                component_argument: &mut arg_call.component_argument,
                undeclared_arguments: &mut arg_call.undeclared_arguments,
                argument_calls: &mut arg_call.nested_calls,
            };
            let mut nested_seen = seen.clone();
            let mut inner = inner;
            let callee = loop {
                arg_call.calls += 1;
                arguments(reader, scope, inner, &mut nested, &mut nested_seen);
                match inner.callee.get_inner_expression() {
                    Expression::CallExpression(next) if !is_list(next) => inner = next,
                    callee => break callee,
                }
            };
            arg_call.undeclared = undeclared_ref(callee, scope);
            target.argument_calls.push(arg_call);
        }
        _ => {}
    }
}
