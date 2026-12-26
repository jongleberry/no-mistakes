use super::UNSUPPORTED;
use crate::test_flow::{syntax::Syntax, Param, Value};
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters};
use oxc_semantic::SymbolId;
use std::sync::Arc;

const DESTRUCTURED: &str = "the helper destructures a parameter the check cannot follow";

pub(super) fn params(
    syntax: &Syntax<'_, '_>,
    params: &FormalParameters<'_>,
) -> Result<(Vec<Param>, Option<SymbolId>), &'static str> {
    let rest = params
        .rest
        .as_ref()
        .map(|rest| {
            let BindingPattern::BindingIdentifier(id) = &rest.rest.argument else {
                return Err("the helper takes rest parameters");
            };
            let symbol = id.symbol_id.get().ok_or(UNSUPPORTED)?;
            if syntax.semantic.scoping().symbol_is_mutated(symbol) {
                return Err("the helper reassigns a parameter");
            }
            Ok(symbol)
        })
        .transpose()?;
    let positional = params
        .items
        .iter()
        .map(|param| {
            if let BindingPattern::ObjectPattern(pattern) = &param.pattern {
                if pattern.rest.is_some() || param.initializer.is_some() {
                    return Err(DESTRUCTURED);
                }
                return pattern
                    .properties
                    .iter()
                    .map(|property| {
                        let key = property.key.static_name().ok_or(DESTRUCTURED)?;
                        let key = key.as_str().ok_or(DESTRUCTURED)?;
                        let (symbol, default) = binding(syntax, &property.value, None)?;
                        Ok((Arc::from(key), symbol, default))
                    })
                    .collect::<Result<Vec<_>, &'static str>>()
                    .map(Param::Object);
            }
            let (symbol, default) = binding(syntax, &param.pattern, param.initializer.as_deref())?;
            Ok(Param::Name(symbol, default))
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    Ok((positional, rest))
}

fn binding(
    syntax: &Syntax<'_, '_>,
    pattern: &BindingPattern<'_>,
    initializer: Option<&Expression<'_>>,
) -> Result<(SymbolId, Option<Value>), &'static str> {
    let (pattern, initializer) = match pattern {
        BindingPattern::AssignmentPattern(assignment) => {
            (&assignment.left, Some(&assignment.right))
        }
        pattern => (pattern, initializer),
    };
    let BindingPattern::BindingIdentifier(id) = pattern else {
        return Err(DESTRUCTURED);
    };
    let symbol = id.symbol_id.get().ok_or(UNSUPPORTED)?;
    if syntax.semantic.scoping().symbol_is_mutated(symbol) {
        return Err("the helper reassigns a parameter");
    }
    let default = initializer
        .map(|expression| match syntax.value(expression) {
            Ok(value @ (Value::Text(_) | Value::Boolean(_) | Value::Number(_))) => Ok(value),
            _ => Err("the helper has a parameter default the check cannot follow"),
        })
        .transpose()?;
    Ok((symbol, default))
}
