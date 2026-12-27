use no_mistakes_playwright::playwright_urls::computed::{
    factory_options, function_options, SuiteOptions,
};
use no_mistakes_playwright::playwright_urls::overrides_project_page;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
};

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Object(bool),
    Factory(String),
    Function(SuiteOptions),
}

pub(in super::super) fn bindings(program: &Program<'_>) -> Bindings {
    let mut result = Bindings::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                        result.insert(name.to_owned(), Binding::Function(function_options(f)));
                    }
                    expr => {
                        if let Some(options) = expr.as_expression().and_then(factory_options) {
                            result.insert("default".to_owned(), Binding::Function(options));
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
                result.insert(id.name.to_string(), Binding::Function(function_options(f)));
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
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => Some(
            Binding::Function(factory_options(expr).unwrap_or(SuiteOptions::Unknown)),
        ),
        _ => None,
    }
}
