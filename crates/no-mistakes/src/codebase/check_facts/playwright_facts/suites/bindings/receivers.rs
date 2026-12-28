use super::Binding;
use no_mistakes_playwright::playwright_urls::computed::{
    factory_options, function_options, KeyStatus, SuiteOptions,
};
use oxc_ast::ast::{
    ArrowFunctionBody, Declaration, ExportDefaultDeclarationKind, Expression, Function,
    FunctionBody, Program, Statement,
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
    output(function).and_then(output_binding).is_some()
}

pub(super) fn function_binding(function: &Function<'_>, keys: &KeyStatus<'_>) -> Binding {
    output(function)
        .and_then(output_binding)
        .unwrap_or_else(|| Binding::Function(function_options(function, keys)))
}

pub(super) fn expression_binding(expr: &Expression<'_>, keys: &KeyStatus<'_>) -> Binding {
    expression_output(expr)
        .and_then(output_binding)
        .unwrap_or_else(|| {
            Binding::Function(factory_options(expr, keys).unwrap_or(SuiteOptions::Unknown))
        })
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
        Expression::FunctionExpression(function) => output(function),
        _ => None,
    }
}

fn returned<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(statement)] = body.statements.as_slice() else {
        return None;
    };
    statement.argument.as_ref()
}

fn output_binding(value: &Expression<'_>) -> Option<Binding> {
    match value.get_inner_expression() {
        Expression::Identifier(id) => Some(Binding::Local(id.name.to_string())),
        Expression::CallExpression(call) => {
            if let Expression::Identifier(id) = call.callee.get_inner_expression() {
                return Some(Binding::Factory(id.name.to_string()));
            }
            let member = call.callee.get_inner_expression().as_member_expression()?;
            let Expression::Identifier(id) = member.object().get_inner_expression() else {
                return None;
            };
            (member.static_property_name()?.as_str()? == "extend")
                .then(|| Binding::Local(id.name.to_string()))
        }
        _ => None,
    }
}
