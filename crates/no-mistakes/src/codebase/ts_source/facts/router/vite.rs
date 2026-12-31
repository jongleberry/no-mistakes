use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, ObjectPropertyKind, Program};

// Only a plugin call in the exported plugins array activates Remix.
pub(super) fn remix(program: &Program<'_>, default: &Expression<'_>) -> Option<bool> {
    let config = match default.get_inner_expression() {
        Expression::CallExpression(call) if call.callee.is_specific_id("defineConfig") => call
            .arguments
            .first()?
            .as_expression()?
            .get_inner_expression(),
        expr => expr,
    };
    let Expression::ObjectExpression(obj) = config else {
        return None;
    };
    let plugins = obj.properties.iter().find_map(|prop| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return None;
        };
        p.key.is_specific_static_name("plugins").then_some(&p.value)
    })?;
    let Expression::ArrayExpression(items) = plugins.get_inner_expression() else {
        return None;
    };
    for stmt in &program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.source.value.as_str() != Some("@remix-run/dev") || import.import_kind.is_type() {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(s) = spec else {
                continue;
            };
            if s.imported.name() != "vitePlugin" || s.import_kind.is_type() {
                continue;
            }
            if items
                .elements
                .iter()
                .filter_map(|e| e.as_expression())
                .any(|expr| {
                    matches!(expr.get_inner_expression(), Expression::CallExpression(call)
                    if call.callee.is_specific_id(s.local.name.as_str()))
                })
            {
                return Some(true);
            }
        }
    }
    None
}
