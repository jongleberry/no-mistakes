use super::{ForwardedKind, ForwardedSummary};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, FormalParameters, Function, Statement,
};

pub(super) fn summarize(function: &Function<'_>) -> Option<ForwardedSummary> {
    if function.generator {
        return None;
    }
    let body = function.body.as_ref()?;
    let expression = sole_call(&body.statements)?;
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    let inner = (call.span.start, call.span.end);
    positional(&function.params, call)
        .map(|kind| ForwardedSummary { kind, inner })
        .or_else(|| reflect(&function.params, call).map(|kind| ForwardedSummary { kind, inner }))
}

fn sole_call<'a, 'b>(statements: &'b [Statement<'a>]) -> Option<&'b Expression<'a>> {
    match statements {
        [Statement::ReturnStatement(statement)] => statement.argument.as_ref(),
        [Statement::ExpressionStatement(statement)] => Some(&statement.expression),
        _ => None,
    }
}

fn plain_parameters<'a>(params: &FormalParameters<'a>) -> Option<Vec<(usize, &'a str)>> {
    let mut names = Vec::new();
    for (index, param) in params.items.iter().enumerate() {
        if param.initializer.is_some() || !param.decorators.is_empty() {
            return None;
        }
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return None;
        };
        if names.iter().any(|(_, name)| *name == id.name.as_str()) {
            return None;
        }
        names.push((index, id.name.as_str()));
    }
    Some(names)
}

fn positional(params: &FormalParameters<'_>, call: &CallExpression<'_>) -> Option<ForwardedKind> {
    if params.rest.is_some() || call.optional {
        return None;
    }
    let names = plain_parameters(params)?;
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let (executor, _) = names
        .iter()
        .find(|(_, name)| *name == callee.name.as_str())
        .copied()?;
    let forwarded = names
        .iter()
        .copied()
        .filter(|(index, _)| *index != executor)
        .collect::<Vec<_>>();
    if forwarded.is_empty()
        || forwarded.len() != call.arguments.len()
        || call
            .arguments
            .iter()
            .any(|argument| argument.as_expression().is_none())
    {
        return None;
    }
    for ((_, name), argument) in forwarded.iter().zip(&call.arguments) {
        let Argument::Identifier(identifier) = argument else {
            return None;
        };
        if identifier.name != *name {
            return None;
        }
    }
    Some(ForwardedKind::ExecutorParameter {
        executor,
        sql: forwarded[0].0,
        binds: forwarded.get(1).map(|(index, _)| *index),
        parameters: names.len(),
    })
}

fn reflect(params: &FormalParameters<'_>, call: &CallExpression<'_>) -> Option<ForwardedKind> {
    if !params.items.is_empty() || call.optional {
        return None;
    }
    let rest = params.rest.as_ref()?;
    let BindingPattern::BindingIdentifier(args) = &rest.rest.argument else {
        return None;
    };
    // Only an exact `Reflect.apply(target, this, args)` layout forwards the
    // rest array; `.call`, `.bind` and method `.apply` spread differently.
    let reflect = unwrap_ts_wrappers(&call.callee);
    let (object, name) = crate::executor_detachment::static_member(reflect)?;
    if name != "apply" || !matches!(object, Expression::Identifier(id) if id.name == "Reflect") {
        return None;
    }
    let target = unwrap_ts_wrappers(call.arguments.first()?.as_expression()?);
    let (receiver, method) = crate::executor_detachment::static_member(target)?;
    if call.arguments.len() != 3 {
        return None;
    }
    let Expression::Identifier(owner) = unwrap_ts_wrappers(receiver) else {
        return None;
    };
    let this = call.arguments.get(1)?.as_expression()?;
    let forwarded = call.arguments.get(2)?.as_expression()?;
    if !matches!(unwrap_ts_wrappers(this), Expression::Identifier(id) if id.name == owner.name)
        || !matches!(
            unwrap_ts_wrappers(forwarded),
            Expression::Identifier(id) if id.name == args.name
        )
    {
        return None;
    }
    if owner.name == args.name {
        return None;
    }
    Some(ForwardedKind::Reflect {
        root: owner.name.to_string(),
        method,
    })
}
