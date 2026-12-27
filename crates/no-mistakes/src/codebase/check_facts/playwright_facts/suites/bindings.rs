use no_mistakes_playwright::playwright_urls::overrides_project_page;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
};

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Object(bool),
    Factory(String),
}

pub(in super::super) fn bindings(program: &Program<'_>) -> Bindings {
    let mut result = Bindings::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            _ => {
                let Some(decl) = statement.as_declaration() else {
                    continue;
                };
                decl
            }
        };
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
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Some(Binding::Object(false))
        }
        _ => None,
    }
}
