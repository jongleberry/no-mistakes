use super::UNSUPPORTED;
use crate::test_flow::{syntax::Syntax, Param, ParamDefault, Value};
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
                if pattern.rest.is_some() {
                    return Err(DESTRUCTURED);
                }
                if let Some(init) = param.initializer.as_deref() {
                    if !matches!(
                        init.get_inner_expression(),
                        Expression::ObjectExpression(object) if object.properties.is_empty()
                    ) {
                        return Err(DESTRUCTURED);
                    }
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
) -> Result<(SymbolId, ParamDefault), &'static str> {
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
    let default = match initializer {
        None => ParamDefault::None,
        Some(expression) => match expression.get_inner_expression() {
            Expression::ObjectExpression(object) if object.properties.is_empty() => {
                ParamDefault::EmptyObject
            }
            _ => match syntax.value(expression) {
                Ok(value @ (Value::Text(_) | Value::Boolean(_) | Value::Number(_))) => {
                    ParamDefault::Literal(value)
                }
                _ => ParamDefault::Opaque,
            },
        },
    };
    Ok((symbol, default))
}
