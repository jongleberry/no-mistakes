//! What a top-level binding is, when JSX can render it by name.

use super::bindings::Body;
use super::facts::FileControls;
use no_mistakes_core::fx::FxHashSet;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, Expression, FormalParameters, Function, FunctionBody,
    IdentifierReference,
};

/// A function that JSX can render by `name`.
pub(super) struct Definition<'s, 'a> {
    pub(super) name: String,
    pub(super) params: &'s FormalParameters<'a>,
    pub(super) body: Body<'s, 'a>,
}

pub(super) enum Value<'s, 'a> {
    Function(&'s FormalParameters<'a>, Body<'s, 'a>),
    Alias(&'s IdentifierReference<'a>),
}

/// See through `memo(…)` and `forwardRef(…)`.
pub(super) fn value<'s, 'a>(expression: &'s Expression<'a>) -> Option<Value<'s, 'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => {
            let body = match &f.body {
                ArrowFunctionBody::FunctionBody(block) => Body::Block(block),
                _ => Body::Expression(f.body.as_expression()?),
            };
            Some(Value::Function(&f.params, body))
        }
        Expression::FunctionExpression(f) => {
            Some(Value::Function(&f.params, block(f.body.as_deref())))
        }
        Expression::Identifier(id) => Some(Value::Alias(id)),
        Expression::CallExpression(call) => {
            let callee = match &call.callee {
                Expression::Identifier(id) => id.name.as_str(),
                Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                _ => return None,
            };
            if !matches!(callee, "memo" | "forwardRef") {
                return None;
            }
            value(call.arguments.first().and_then(Argument::as_expression)?)
        }
        _ => None,
    }
}

pub(super) fn declare<'s, 'a>(
    name: &str,
    found: Value<'s, 'a>,
    traceable: bool,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    match found {
        Value::Function(params, body) => Some(Definition {
            name: name.to_owned(),
            params,
            body,
        }),
        Value::Alias(local) => {
            if traceable {
                followed.insert(local.span.start);
                if local.name != name {
                    facts
                        .aliases
                        .insert(name.to_owned(), local.name.to_string());
                }
            }
            None
        }
    }
}

pub(super) fn function<'s, 'a>(name: &str, f: &'s Function<'a>) -> Definition<'s, 'a> {
    Definition {
        name: name.to_owned(),
        params: &f.params,
        body: block(f.body.as_deref()),
    }
}

pub(super) fn block<'s, 'a>(body: Option<&'s FunctionBody<'a>>) -> Body<'s, 'a> {
    body.map_or(Body::Missing, Body::Block)
}
