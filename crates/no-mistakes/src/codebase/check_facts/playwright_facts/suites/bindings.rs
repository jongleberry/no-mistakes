use no_mistakes_playwright::playwright_urls::computed::{KeyStatus, SuiteOptions};
use no_mistakes_playwright::playwright_urls::overrides_project_page;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
};

mod keys;
mod receivers;
pub(in crate::codebase::check_facts) use receivers::has_factory_declaration;

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Object(bool),
    Factory(String),
    Function(SuiteOptions),
}

pub(in super::super) fn bindings(
    program: &Program<'_>,
    scope: Option<&oxc_semantic::Scoping>,
) -> Bindings {
    let values = keys::key_values(program);
    let key_status = keys::status(program, &values);
    let mut result = Bindings::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        if f.id.is_none() || valid_function(f, scope) {
                            let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                            result.insert(
                                name.to_owned(),
                                receivers::function_binding(f, &key_status),
                            );
                        }
                    }
                    expr => {
                        if let Some(
                            value @ (Expression::ArrowFunctionExpression(_)
                            | Expression::FunctionExpression(_)),
                        ) = expr.as_expression().map(Expression::get_inner_expression)
                        {
                            result.insert(
                                "default".to_owned(),
                                receivers::expression_binding(value, &key_status),
                            );
                        }
                    }
                }
                continue;
            }
            _ => {
                let Some(decl) = statement.as_declaration() else {
                    continue;
                };
                decl
            }
        };
        if let Declaration::FunctionDeclaration(f) = decl {
            if let Some(id) = &f.id {
                if valid_function(f, scope) {
                    result.insert(
                        id.name.to_string(),
                        receivers::function_binding(f, &key_status),
                    );
                }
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
            if let Some(value) = binding(init.get_inner_expression(), &key_status) {
                result.insert(id.name.to_string(), value);
            }
        }
    }
    result
}

fn valid_function(
    function: &oxc_ast::ast::Function<'_>,
    scope: Option<&oxc_semantic::Scoping>,
) -> bool {
    if !receivers::is_receiver_factory(function) {
        return true;
    }
    let Some((id, scope)) = function.id.as_ref().zip(scope) else {
        return false;
    };
    let Some(symbol) = id.symbol_id.get() else {
        return false;
    };
    !scope.symbol_is_mutated(symbol) && scope.symbol_redeclarations(symbol).is_empty()
}

fn binding(expr: &Expression<'_>, keys: &KeyStatus<'_>) -> Option<Binding> {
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
                    if prop.key.as_expression().and_then(|key| keys(key, false)) == Some(true) {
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
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Some(receivers::expression_binding(expr, keys))
        }
        _ => None,
    }
}
