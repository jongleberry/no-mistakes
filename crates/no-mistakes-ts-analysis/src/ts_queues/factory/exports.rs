/// The names under which a module exports each of its top-level bindings.
fn collect_exported_names(stmts: &[Statement<'_>]) -> HashMap<String, Vec<String>> {
    let mut exported: HashMap<String, Vec<String>> = HashMap::new();
    let mut add = |local: &str, name: String| {
        exported.entry(local.to_string()).or_default().push(name);
    };
    for stmt in stmts {
        match stmt {
            Statement::ExportDeclaration(export) => {
                let oxc_ast::ast::Declaration::VariableDeclaration(v) = &export.declaration else {
                    continue;
                };
                for binding in v.declarations.iter().filter_map(declared_name) {
                    add(binding, binding.to_string());
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    let local = module_export_name_str(&specifier.local);
                    add(&local, module_export_name_str(&specifier.exported));
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(Expression::Identifier(id)) = export.declaration.as_expression() {
                    add(id.name.as_str(), "default".to_string());
                }
            }
            _ => {}
        }
    }
    exported
}

fn declared_name<'a>(declarator: &'a oxc_ast::ast::VariableDeclarator<'_>) -> Option<&'a str> {
    match &declarator.id {
        oxc_ast::ast::BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}
