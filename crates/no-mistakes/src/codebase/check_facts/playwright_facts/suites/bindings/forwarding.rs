use super::{Binding, Bindings};
use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, Expression, FormalParameters, Program, Statement,
};

/// A wrapper's call and each assigned hook have independent targets. The
/// resolver must still prove the target is a test in the declaring module.
#[derive(Default)]
pub(in super::super::super) struct Targets {
    call: Option<String>,
    hooks: Vec<(String, String)>,
}

impl Targets {
    pub(super) fn new(params: &FormalParameters<'_>, body: Option<&Expression<'_>>) -> Self {
        Self {
            call: body.and_then(|expr| forwarded(params, expr)),
            ..Self::default()
        }
    }

    pub(in super::super) fn target(&self, hook: Option<&str>) -> Option<&String> {
        match hook {
            None => self.call.as_ref(),
            Some(name) => self
                .hooks
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, target)| target),
        }
    }
}

fn forwarded(params: &FormalParameters<'_>, expr: &Expression<'_>) -> Option<String> {
    let expr = match expr.get_inner_expression() {
        Expression::AwaitExpression(wait) => wait.argument.get_inner_expression(),
        expr => expr,
    };
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
        return None;
    };
    let count = params.items.len();
    if call.arguments.len() != count + usize::from(params.rest.is_some()) {
        return None;
    }
    // A parameter that shadows the target cannot refer to a module binding.
    let same = |pattern: &BindingPattern<'_>, value: &Expression<'_>| {
        matches!((pattern, value.get_inner_expression()),
            (BindingPattern::BindingIdentifier(id), Expression::Identifier(arg))
                if id.name == arg.name && id.name != callee.name)
    };
    for (param, arg) in params.items.iter().zip(&call.arguments) {
        if !same(&param.pattern, arg.as_expression()?) {
            return None;
        }
    }
    if let Some(rest) = &params.rest {
        let Argument::SpreadElement(spread) = &call.arguments[count] else {
            return None;
        };
        if !same(&rest.rest.argument, &spread.argument) {
            return None;
        }
    } else if count < 2 {
        return None;
    }
    Some(callee.name.to_string())
}

pub(super) fn hooks(program: &Program<'_>, bindings: &mut Bindings) {
    for statement in &program.body {
        let Statement::ExpressionStatement(statement) = statement else {
            continue;
        };
        let Expression::AssignmentExpression(write) = statement.expression.get_inner_expression()
        else {
            continue;
        };
        let AssignmentTarget::StaticMemberExpression(left) = &write.left else {
            continue;
        };
        let Expression::Identifier(local) = left.object.get_inner_expression() else {
            continue;
        };
        let Some(Binding::Function { forwards, .. }) = bindings.get_mut(local.name.as_str()) else {
            continue;
        };
        let key = left.property.name.as_str();
        forwards.hooks.retain(|(name, _)| name != key);
        if let Expression::StaticMemberExpression(right) = write.right.get_inner_expression() {
            if write.operator.is_assign() && right.property.name == left.property.name {
                if let Expression::Identifier(target) = right.object.get_inner_expression() {
                    forwards
                        .hooks
                        .push((key.to_owned(), target.name.to_string()));
                }
            }
        }
    }
}
