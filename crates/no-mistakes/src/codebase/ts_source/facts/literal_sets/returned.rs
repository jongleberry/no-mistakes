//! Calls that give back an argument, so a literal in the argument is the value.
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingPattern, CallExpression, Declaration, Expression,
    FormalParameters, Function, Program, Statement,
};
use std::collections::BTreeMap;

/// The module's own functions that only return one of their parameters, with the
/// position of that parameter.
#[derive(Default)]
pub(super) struct Helpers(BTreeMap<String, usize>);

impl Helpers {
    pub(super) fn in_module(program: &Program<'_>) -> Self {
        let mut helpers = BTreeMap::new();
        for statement in &program.body {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                other => other.as_declaration(),
            };
            match declaration {
                Some(Declaration::FunctionDeclaration(function)) => {
                    let name = function.id.as_ref().map(|id| id.name.to_string());
                    helpers.extend(name.zip(from_function(function)));
                }
                Some(Declaration::VariableDeclaration(vars)) if vars.kind.is_const() => {
                    for var in &vars.declarations {
                        let BindingPattern::BindingIdentifier(id) = &var.id else {
                            continue;
                        };
                        let position = var.init.as_ref().and_then(from_expression);
                        helpers.extend(position.map(|position| (id.name.to_string(), position)));
                    }
                }
                _ => {}
            }
        }
        Self(helpers)
    }

    /// The expression that `value` is, without the calls that only pass it on.
    pub(super) fn unwrap<'e, 'a>(&self, value: &'e Expression<'a>) -> &'e Expression<'a> {
        let mut value = value.get_inner_expression();
        while let Expression::CallExpression(call) = value {
            let Some(argument) = self.returned_argument(call) else {
                break;
            };
            value = argument.get_inner_expression();
        }
        value
    }

    fn returned_argument<'e, 'a>(
        &self,
        call: &'e CallExpression<'a>,
    ) -> Option<&'e Expression<'a>> {
        if let Some(argument) = frozen(call) {
            return Some(argument);
        }
        let Expression::Identifier(callee) = &call.callee else {
            return None;
        };
        let position = *self.0.get(callee.name.as_str())?;
        let arguments = call.arguments.get(..=position)?;
        let spread = |argument: &Argument<'_>| matches!(argument, Argument::SpreadElement(_));
        if arguments.iter().any(spread) {
            return None;
        }
        arguments[position].as_expression()
    }
}

/// `Object.freeze(value)` returns the value it is given.
fn frozen<'e, 'a>(call: &'e CallExpression<'a>) -> Option<&'e Expression<'a>> {
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    argument
        .as_expression()
        .filter(|_| call.callee.is_specific_member_access("Object", "freeze"))
}

fn from_expression(value: &Expression<'_>) -> Option<usize> {
    match value.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => from_arrow(arrow),
        Expression::FunctionExpression(function) => from_function(function),
        _ => None,
    }
}

fn from_arrow(arrow: &ArrowFunctionExpression<'_>) -> Option<usize> {
    let returned = match arrow.get_expression() {
        Some(value) => Some(value),
        None => only_return(&arrow.get_function_body()?.statements),
    };
    parameter(&arrow.params, returned.filter(|_| !arrow.r#async)?)
}

fn from_function(function: &Function<'_>) -> Option<usize> {
    let returned = only_return(&function.body.as_ref()?.statements);
    let direct = !function.r#async && !function.generator;
    parameter(&function.params, returned.filter(|_| direct)?)
}

/// Any other statement could change the parameter before it is returned.
fn only_return<'e, 'a>(statements: &'e [Statement<'a>]) -> Option<&'e Expression<'a>> {
    match statements {
        [Statement::ReturnStatement(statement)] => statement.argument.as_ref(),
        _ => None,
    }
}

fn parameter(params: &FormalParameters<'_>, returned: &Expression<'_>) -> Option<usize> {
    let Expression::Identifier(name) = Helpers::default().unwrap(returned) else {
        return None;
    };
    params.items.iter().position(|param| {
        matches!(&param.pattern, BindingPattern::BindingIdentifier(id) if id.name == name.name)
    })
}
