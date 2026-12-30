mod spec;

use super::facts::Item;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::Scoping;
pub(super) use spec::parse_object_spec;

#[derive(Clone)]
pub(super) enum ObjectValuesCall {
    Valid(ObjectTarget),
    Invalid(String),
}

#[derive(Clone)]
pub(super) enum ObjectTarget {
    Binding(String),
    Inline(ObjectSpec),
}

#[derive(Clone)]
pub(super) enum ObjectSpec {
    Valid(Vec<ObjectEntry>),
    Invalid(String),
}

#[derive(Clone)]
pub(super) struct ObjectEntry {
    pub key: String,
    pub value: ObjectValue,
}

#[derive(Clone)]
pub(super) enum ObjectValue {
    Items(Vec<Item>),
    Binding(String),
    Invalid(String),
}

pub(super) fn parse_object_values_flat(
    expr: &Expression<'_>,
    scoping: &Scoping,
) -> Option<ObjectValuesCall> {
    let (call, call_opt) = call_expr(expr)?;
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name.as_str() == "values" && is_object_id(&member.object) {
        return invalid("`Object.values(...)` must be followed by `.flat()` or `.flat(1)`");
    }
    if member.property.name.as_str() != "flat" {
        return None;
    }
    let (values_call, values_opt) = call_expr(&member.object)?;
    let Expression::StaticMemberExpression(values_member) = unwrap_ts_wrappers(&values_call.callee)
    else {
        return None;
    };
    let Expression::Identifier(object_id) = unwrap_ts_wrappers(&values_member.object) else {
        return None;
    };
    if values_member.property.name.as_str() != "values" || object_id.name.as_str() != "Object" {
        return None;
    }
    if call_opt || member.optional || values_opt || values_member.optional {
        return invalid("optional chaining on `Object.values(...).flat()` is not supported");
    }
    if scoping
        .get_reference(object_id.reference_id())
        .symbol_id()
        .is_some()
    {
        return invalid(
            "`Object` is shadowed, so `Object.values(...).flat()` is not the global method",
        );
    }
    if !is_flat_depth_one(call) {
        return invalid("`.flat()` only supports no arguments or depth `1`");
    }
    let Some(target) = single_arg_expr(&values_call.arguments) else {
        return invalid("`Object.values(...)` must take exactly one argument");
    };
    Some(match target {
        Expression::Identifier(id) => {
            ObjectValuesCall::Valid(ObjectTarget::Binding(id.name.to_string()))
        }
        Expression::ObjectExpression(object) => {
            ObjectValuesCall::Valid(ObjectTarget::Inline(parse_object_spec(object, scoping)))
        }
        _ => ObjectValuesCall::Invalid(
            "`Object.values(...)` argument must be a static object literal or binding name".into(),
        ),
    })
}

fn call_expr<'a, 'b>(expr: &'b Expression<'a>) -> Option<(&'b CallExpression<'a>, bool)> {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => Some((call, call.optional)),
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => Some((call, true)),
            _ => None,
        },
        _ => None,
    }
}

fn invalid(msg: &str) -> Option<ObjectValuesCall> {
    Some(ObjectValuesCall::Invalid(msg.into()))
}

fn single_arg_expr<'a, 'b>(args: &'b [oxc_ast::ast::Argument<'a>]) -> Option<&'b Expression<'a>> {
    match args {
        [arg] => arg.as_expression().map(unwrap_ts_wrappers),
        _ => None,
    }
}

fn is_object_id(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id) if id.name.as_str() == "Object")
}

fn is_flat_depth_one(call: &CallExpression<'_>) -> bool {
    match call.arguments.as_slice() {
        [] => true,
        [arg] => matches!(
            arg.as_expression().map(unwrap_ts_wrappers),
            Some(Expression::NumericLiteral(lit)) if lit.value == 1.0
        ),
        _ => false,
    }
}
