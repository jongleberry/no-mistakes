use no_mistakes_playwright::playwright_urls::overrides_project_page;
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, Program, Statement, VariableDeclaration,
};

pub(super) fn status<'a>(
    program: &'a Program<'a>,
    values: &'a FxHashMap<String, bool>,
) -> impl Fn(&Expression<'_>, bool) -> Option<bool> + 'a {
    move |value, preset| match value.get_inner_expression() {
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
        Expression::Identifier(id) => values.get(id.name.as_str()).copied(),
        Expression::StringLiteral(key) => {
            key.value.as_str().map(|key| !overrides_project_page(key))
        }
        _ => None,
    }
}

pub(super) fn key_values(program: &Program<'_>) -> FxHashMap<String, bool> {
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
