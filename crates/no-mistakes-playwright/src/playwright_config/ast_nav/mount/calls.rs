use super::{declarations, BTreeMap, BTreeSet, Expression, Program};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, FormalParameters, FunctionBody, ObjectPropertyKind,
    Statement,
};

/// A local factory may accept a mode or options instead of a Next config.
/// Prefer its return unless it forwards an input through a wrapper.
pub(super) fn parameters<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    call: &'a CallExpression<'a>,
    arguments: &[Option<&'a Expression<'a>>],
    written: &MountWrites,
    locals: Option<&BTreeMap<String, &'a oxc_ast::ast::Function<'a>>>,
) -> Option<&'a FormalParameters<'a>> {
    let use_defaults = |params: &FormalParameters<'_>| {
        params.items.iter().enumerate().any(|(index, param)| {
            param.initializer.is_some()
                && supplied(arguments, index, bindings, written).is_none_or(|value| {
                    super::patterns::maybe_undefined(value, bindings, Some(written))
                })
        })
    };
    let mut callee = call.callee.get_inner_expression();
    let mut seen = BTreeSet::new();
    loop {
        if callee.as_member_expression().is_some() {
            let selected = super::patterns::supplied(callee, bindings, Some(written))?;
            if std::ptr::eq(callee, selected) {
                return None;
            }
            callee = selected;
        }
        let Expression::Identifier(id) = callee else {
            break;
        };
        if !seen.insert(id.name.as_str()) {
            return None;
        }
        if let Some(value) = bindings.get(id.name.as_str()) {
            callee = value.get_inner_expression();
        } else {
            if let Some(function) = locals.and_then(|map| map.get(id.name.as_str())) {
                return Some(&function.params);
            }
            return declarations::find(program, Some(id.name.as_str()))
                .filter(|function| {
                    use_defaults(&function.params)
                        || factory_body(
                            function.body.as_deref(),
                            &function.params,
                            bindings,
                            written.tracked_keys(),
                        )
                })
                .map(|function| function.params.as_ref());
        }
    }
    match callee {
        Expression::ArrowFunctionExpression(arrow) => (use_defaults(&arrow.params)
            || match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => {
                    factory_body(Some(body), &arrow.params, bindings, written.tracked_keys())
                }
                body => body.as_expression().is_some_and(|value| {
                    factory_value(value, &arrow.params, bindings, written.tracked_keys())
                }),
            })
        .then_some(&arrow.params),
        Expression::FunctionExpression(function) => (use_defaults(&function.params)
            || factory_body(
                function.body.as_deref(),
                &function.params,
                bindings,
                written.tracked_keys(),
            ))
        .then_some(&function.params),
        _ => None,
    }
}

fn factory_body<'a>(
    body: Option<&'a FunctionBody<'a>>,
    params: &FormalParameters<'_>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    tracked_keys: &[&str],
) -> bool {
    let Some(body) = body else { return false };
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret
            .argument
            .as_ref()
            .is_some_and(|value| factory_value(value, params, bindings, tracked_keys)),
        _ => true,
    }
}

fn factory_value<'a>(
    value: &'a Expression<'a>,
    params: &FormalParameters<'_>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    tracked_keys: &[&str],
) -> bool {
    let forwards = |expression: &Expression<'_>| {
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        params
            .items
            .first()
            .and_then(|param| super::super::binding_identifier_name(&param.pattern))
            == Some(id.name.as_str())
    };
    if let Expression::ObjectExpression(object) = value.get_inner_expression() {
        let forwarded: BTreeSet<_> = object
            .properties
            .iter()
            .filter_map(|item| match item {
                ObjectPropertyKind::SpreadProperty(spread) if forwards(&spread.argument) => {
                    Some(spread.span.start)
                }
                _ => None,
            })
            .collect();
        return forwarded.is_empty()
            || tracked_keys.iter().any(|key| {
                !matches!(
                    super::super::lookup_skipping(object, bindings, key, &forwarded, &mut None),
                    super::super::Property::Absent
                )
            });
    }
    !forwards(value)
}

fn supplied<'a>(
    arguments: &[Option<&'a Expression<'a>>],
    index: usize,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
) -> Option<&'a Expression<'a>> {
    let arg = arguments.get(index).copied().flatten()?;
    super::patterns::supplied(arg, bindings, Some(written))
}

pub(super) fn bind_arguments<'a>(
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    params: &'a FormalParameters<'a>,
    arguments: &[Option<&'a Expression<'a>>],
    written: &MountWrites,
) {
    let caller = bindings.clone();
    for (index, param) in params.items.iter().enumerate() {
        // Arguments use caller scope. Defaults can refer to earlier parameters.
        let argument = supplied(arguments, index, &caller, written);
        if let Some(value) = argument {
            super::arguments::capture(value, params, &caller, bindings, written);
        }
        if let Some(default) = param.initializer.as_deref().filter(|_| {
            argument.is_some_and(|value| {
                super::patterns::maybe_undefined(value, &caller, Some(written))
            })
        }) {
            super::patterns::possible_default(&param.pattern, default, bindings);
        }
        let value = argument.or_else(|| {
            param
                .initializer
                .as_deref()
                .map(|expr| super::patterns::resolve(expr, bindings))
        });
        if let Some(value) = value {
            super::patterns::bind_pattern(&param.pattern, value, bindings, Some(written));
        }
    }
    let Some(rest) = &params.rest else { return };
    let values: Vec<_> = arguments
        .iter()
        .skip(params.items.len())
        .map(|arg| arg.and_then(|value| super::patterns::supplied(value, &caller, Some(written))))
        .collect();
    super::patterns::bind_rest(&rest.rest.argument, &values, bindings, Some(written));
}
