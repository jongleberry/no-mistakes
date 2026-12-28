use no_mistakes_playwright::playwright_urls::computed::{
    factory_options, function_options, KeyStatus, SuiteOptions,
};
use no_mistakes_playwright::playwright_urls::overrides_project_page;
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
    VariableDeclaration,
};

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Object(bool),
    Written(SuiteOptions),
    Factory(String),
    Function(SuiteOptions),
}

pub(in super::super) fn bindings(program: &Program<'_>) -> Bindings {
    let key_values = key_values(program);
    let keys = |value: &Expression<'_>, preset: bool| match value.get_inner_expression() {
        Expression::Identifier(id) if preset => Some(program.body.iter().any(|statement| {
            let Statement::ImportDeclaration(import) = statement else {
                return false;
            };
            matches!(
                import.source.value.as_str(),
                Some("@playwright/test" | "playwright/test")
            ) && import.specifiers.iter().flatten().any(|spec| {
                matches!(spec,
                    oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if spec.local.name == id.name && spec.imported.name() == "devices")
            })
        })),
        _ if preset => None,
        Expression::Identifier(id) => key_values.get(id.name.as_str()).copied(),
        Expression::StringLiteral(key) => {
            key.value.as_str().map(|key| !overrides_project_page(key))
        }
        _ => None,
    };
    let mut result = Bindings::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                        result.insert(
                            name.to_owned(),
                            Binding::Function(function_options(f, &keys)),
                        );
                    }
                    expr => {
                        if let Some(options) = expr
                            .as_expression()
                            .and_then(|value| factory_options(value, &keys))
                        {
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
                result.insert(
                    id.name.to_string(),
                    Binding::Function(function_options(f, &keys)),
                );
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
            if let Some(value) = binding(init.get_inner_expression(), &keys) {
                result.insert(id.name.to_string(), value);
            }
        }
    }
    writes::apply(program, &mut result);
    result
}

mod writes;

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
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => Some(
            Binding::Function(factory_options(expr, keys).unwrap_or(SuiteOptions::Unknown)),
        ),
        _ => None,
    }
}

fn key_values(program: &Program<'_>) -> FxHashMap<String, bool> {
    let mut values = fx_map();
    let mut aliases = Vec::new();
    for declaration in program.body.iter().filter_map(variables) {
        if !declaration.kind.is_const() {
            continue;
        }
        for variable in &declaration.declarations {
            let (BindingPattern::BindingIdentifier(binding), Some(init)) =
                (&variable.id, &variable.init)
            else {
                continue;
            };
            match init.get_inner_expression() {
                Expression::StringLiteral(value) => {
                    if let Some(key) = value.value.as_str() {
                        values.insert(binding.name.to_string(), !overrides_project_page(key));
                    }
                }
                Expression::Identifier(source) => {
                    aliases.push((binding.name.to_string(), source.name.to_string()));
                }
                _ => {}
            }
        }
    }
    for _ in 0..aliases.len() {
        let mut changed = false;
        for (target, source) in &aliases {
            if values.contains_key(target) {
                continue;
            }
            if let Some(value) = values.get(source).copied() {
                values.insert(target.clone(), value);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    values
}

fn variables<'a>(statement: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    match statement {
        Statement::VariableDeclaration(declaration) => Some(declaration),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => Some(declaration),
            _ => None,
        },
        _ => None,
    }
}
