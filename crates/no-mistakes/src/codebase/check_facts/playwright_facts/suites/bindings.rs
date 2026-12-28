use no_mistakes_playwright::playwright_urls::overrides_project_page;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
};

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Object(bool),
    Factory(String),
    Returns(Box<Binding>),
}

fn declarations<'a>(program: &'a Program<'a>) -> impl Iterator<Item = &'a Declaration<'a>> {
    program.body.iter().filter_map(|statement| match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => statement.as_declaration(),
    })
}

pub(in crate::codebase::check_facts) fn has_factory_declaration(program: &Program<'_>) -> bool {
    declarations(program).any(
        |decl| matches!(decl, Declaration::FunctionDeclaration(f) if function_result(f).is_some()),
    )
}

pub(in super::super) fn bindings(
    program: &Program<'_>,
    scope: Option<&oxc_semantic::Scoping>,
) -> Bindings {
    let mut result = Bindings::new();
    for decl in declarations(program) {
        if let Declaration::FunctionDeclaration(function) = decl {
            let (Some(id), Some(scope)) = (&function.id, scope) else {
                continue;
            };
            let Some(symbol) = id.symbol_id.get() else {
                continue;
            };
            if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
                continue;
            }
            if let Some(value) = function_result(function) {
                result.insert(id.name.to_string(), value);
            }
        }
        let Declaration::VariableDeclaration(vars) = decl else {
            continue;
        };
        if !vars.kind.is_const() {
            continue;
        }
        for var in &vars.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(init)) = (&var.id, &var.init) else {
                continue;
            };
            if let Some(value) = binding(init.get_inner_expression()) {
                result.insert(id.name.to_string(), value);
            }
        }
    }
    result
}

fn binding(expr: &Expression<'_>) -> Option<Binding> {
    match expr {
        Expression::Identifier(id) => Some(Binding::Local(id.name.to_string())),
        Expression::ObjectExpression(object) => {
            let mut opaque = false;
            for prop in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(prop) = prop {
                    if let Some(key) =
                        no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
                    {
                        if overrides_project_page(&key) {
                            return Some(Binding::Object(true));
                        }
                        continue;
                    }
                }
                opaque = true;
            }
            (!opaque).then_some(Binding::Object(false))
        }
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
        Expression::ArrowFunctionExpression(arrow) => {
            let value = match &arrow.body {
                oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) => returned(body),
                body => body.as_expression(),
            };
            let result = value
                .filter(|_| {
                    !arrow.r#async && arrow.params.items.is_empty() && arrow.params.rest.is_none()
                })
                .and_then(output);
            Some(result.unwrap_or(Binding::Object(false)))
        }
        Expression::FunctionExpression(function) => {
            Some(function_result(function).unwrap_or(Binding::Object(false)))
        }
        _ => None,
    }
}

fn function_result(function: &oxc_ast::ast::Function<'_>) -> Option<Binding> {
    if function.r#async
        || function.generator
        || !function.params.items.is_empty()
        || function.params.rest.is_some()
    {
        return None;
    }
    output(returned(function.body.as_deref()?)?)
}

fn returned<'a>(body: &'a oxc_ast::ast::FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(statement)] = body.statements.as_slice() else {
        return None;
    };
    statement.argument.as_ref()
}

fn output(value: &Expression<'_>) -> Option<Binding> {
    let value = value.get_inner_expression();
    match value {
        Expression::Identifier(_)
        | Expression::CallExpression(_)
        | Expression::ObjectExpression(_) => {
            binding(value).map(|value| Binding::Returns(Box::new(value)))
        }
        _ => None,
    }
}
