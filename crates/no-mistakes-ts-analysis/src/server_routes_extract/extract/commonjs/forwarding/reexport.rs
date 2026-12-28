use super::{Expression, FileFacts, ForwardTarget, Program, Statement};

// Plain require bindings are not ESM imports. Look only at module-level
// declarations so a shadowing local cannot supply a child for the export.
pub(in crate::server_routes_extract::extract::commonjs) fn reexport(
    program: &Program<'_>,
    name: &str,
    facts: &FileFacts,
) -> Option<Vec<ForwardTarget>> {
    if let Some(import) = facts.imports.iter().find(|import| import.local == name) {
        return Some(vec![ForwardTarget::Module(
            import.source.clone(),
            import.imported.clone(),
        )]);
    }
    program.body.iter().find_map(|statement| {
        let Statement::VariableDeclaration(vars) = statement else {
            return None;
        };
        vars.declarations.iter().find_map(|var| {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &var.id else {
                return None;
            };
            if id.name != name {
                return None;
            }
            let init = var.init.as_ref()?.get_inner_expression();
            if let Some(source) = super::super::server_module_from_require(init) {
                return Some(vec![ForwardTarget::Module(
                    source.into_owned(),
                    "default".into(),
                )]);
            }
            let Expression::CallExpression(call) = init else {
                return None;
            };
            let Expression::Identifier(factory) = &call.callee else {
                return None;
            };
            let import = facts
                .imports
                .iter()
                .find(|import| import.local == factory.name.as_str())?;
            Some(vec![ForwardTarget::Module(
                import.source.clone(),
                import.imported.clone(),
            )])
        })
    })
}
