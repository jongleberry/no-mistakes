use super::{Binding, Path};
use no_mistakes_playwright::playwright_urls::computed::{
    factory_options, function_options, KeyStatus, SuiteOptions,
};
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    FormalParameters, Function, FunctionBody, Program, Statement,
};

pub(in crate::codebase::check_facts) fn has_factory_declaration(program: &Program<'_>) -> bool {
    program.body.iter().any(|statement| {
        let declaration = match statement {
            Statement::ExportDefaultDeclaration(export) => {
                return matches!(&export.declaration,
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) if is_receiver_factory(f));
            }
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            _ => statement.as_declaration(),
        };
        matches!(declaration, Some(Declaration::FunctionDeclaration(f)) if is_receiver_factory(f))
    })
}

pub(super) fn is_receiver_factory(function: &Function<'_>) -> bool {
    output(function).is_some_and(|expr| {
        matches!(
            expr.get_inner_expression(),
            Expression::Identifier(_) | Expression::CallExpression(_)
        )
    })
}

pub(super) fn function_binding(
    function: &Function<'_>,
    keys: &KeyStatus<'_>,
    path: &Path,
) -> Binding {
    output(function)
        .and_then(|value| output_binding(value, keys, path))
        .unwrap_or_else(|| Binding::Function {
            options: function_options(function, keys),
            invokes_callback: invokes_parameter(
                &function.params,
                function.body.as_deref().and_then(single_expression),
            ),
        })
}

pub(super) fn expression_binding(
    expr: &Expression<'_>,
    keys: &KeyStatus<'_>,
    path: &Path,
) -> Binding {
    if let Expression::FunctionExpression(function) = expr {
        return function_binding(function, keys, path);
    }
    expression_output(expr)
        .and_then(|value| output_binding(value, keys, path))
        .unwrap_or_else(|| {
            let invokes_callback = match expr {
                Expression::ArrowFunctionExpression(arrow) => invokes_parameter(
                    &arrow.params,
                    arrow
                        .get_expression()
                        .or_else(|| arrow.get_function_body().and_then(single_expression)),
                ),
                _ => false,
            };
            Binding::Function {
                options: factory_options(expr, keys).unwrap_or(SuiteOptions::Unknown),
                invokes_callback,
            }
        })
}

// Restrict helper proof to a body that directly runs its callback.
// Passing that callback to another function may register a Playwright test.
fn single_expression<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    match body.statements.as_slice() {
        [Statement::ExpressionStatement(statement)] => Some(&statement.expression),
        _ => returned(body),
    }
}

fn invokes_parameter(params: &FormalParameters<'_>, body: Option<&Expression<'_>>) -> bool {
    let Some(param) = params
        .items
        .last()
        .filter(|param| param.initializer.is_none())
    else {
        return false;
    };
    let Some(mut expr) = body.map(Expression::get_inner_expression) else {
        return false;
    };
    if let Expression::AwaitExpression(wait) = expr {
        expr = wait.argument.get_inner_expression();
    }
    let Expression::CallExpression(call) = expr else {
        return false;
    };
    matches!((&param.pattern, call.callee.get_inner_expression()),
        (BindingPattern::BindingIdentifier(binding), Expression::Identifier(callee))
            if binding.name == callee.name)
}

fn output<'a>(function: &'a Function<'a>) -> Option<&'a Expression<'a>> {
    if function.r#async
        || function.generator
        || !function.params.items.is_empty()
        || function.params.rest.is_some()
    {
        return None;
    }
    returned(function.body.as_deref()?)
}

fn expression_output<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => {
            if arrow.r#async || !arrow.params.items.is_empty() || arrow.params.rest.is_some() {
                return None;
            }
            match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => returned(body),
                body => body.as_expression(),
            }
        }
        _ => None,
    }
}

fn returned<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(statement)] = body.statements.as_slice() else {
        return None;
    };
    statement.argument.as_ref()
}

fn output_binding(value: &Expression<'_>, keys: &KeyStatus<'_>, path: &Path) -> Option<Binding> {
    match value.get_inner_expression() {
        Expression::Identifier(id) => Some(Binding::Local(id.name.to_string())),
        Expression::CallExpression(call) => super::calls::binding(call, keys, path),
        _ => None,
    }
}
