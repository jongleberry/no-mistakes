//! Use arity only to exclude impossible overloads. Argument types may be
//! ambiguous, so every remaining declaration must independently prove the call.
use super::declared::method_returns;
use super::prove::{prove, Env};
use super::{Module, Type};
use oxc_ast::ast::{Argument, CallExpression, FormalParameters};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MethodCall {
    pub(super) name: String,
    count: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Signature {
    min: usize,
    max: Option<usize>,
    pub result: Type,
}

impl MethodCall {
    pub(crate) fn new(name: &str, call: &CallExpression<'_>) -> Self {
        let spread = call
            .arguments
            .iter()
            .any(|a| matches!(a, Argument::SpreadElement(_)));
        Self {
            name: name.to_owned(),
            count: (!spread).then_some(call.arguments.len()),
        }
    }

    pub(super) fn matches(&self, signature: &Signature) -> bool {
        self.count.is_none_or(|count| {
            count >= signature.min && signature.max.is_none_or(|max| count <= max)
        })
    }
}

impl Signature {
    pub(super) fn new(params: &FormalParameters<'_>, result: Type) -> Self {
        // A trailing void parameter can be omitted, even through an alias.
        // Only use a required function parameter (e.g. a callback) as a lower bound.
        let min = params
            .items
            .iter()
            .rposition(|param| {
                !param.optional
                    && param.initializer.is_none()
                    && param.type_annotation.as_ref().is_some_and(|ty| {
                        matches!(ty.type_annotation, oxc_ast::ast::TSType::TSFunctionType(_))
                    })
            })
            .map_or(0, |index| index + 1);
        Self {
            min,
            max: params.rest.is_none().then_some(params.items.len()),
            result,
        }
    }
}

pub(super) fn call(
    env: &Env<'_>,
    base: &Type,
    method: &MethodCall,
    awaited: bool,
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    let name = &method.name;
    let returns = method_returns(env, base, method, file, module)?;
    if returns.is_empty() {
        return Err(format!("missing method {name} for this argument count; declare a matching executor return type"));
    }
    let ambiguous = returns.len() > 1;
    for (returned, at, home) in returns {
        let returned = match returned {
            Type::Promise(inner) if awaited && !home.names.contains_key("Promise") => *inner,
            other => other,
        };
        prove(env, &returned, path, &at, &home).map_err(|reason| {
            if ambiguous {
                format!("{name}() overload returns: {reason}; narrow the call or declare an executor return on every matching overload")
            } else {
                format!("{name}() returns: {reason}")
            }
        })?;
    }
    Ok(())
}
