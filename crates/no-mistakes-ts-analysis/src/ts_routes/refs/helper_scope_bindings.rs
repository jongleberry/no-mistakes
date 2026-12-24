fn register_helper_bindings_from_statement(
    stmt: &Statement<'_>,
    bindings: &mut RouteHelperBindings,
    local_helpers: &HashSet<String>,
) {
    match stmt {
        Statement::VariableDeclaration(var_decl) => {
            remove_shadowed_helper_var_bindings(var_decl, bindings, local_helpers);
        }
        Statement::FunctionDeclaration(func)
            if !function_declaration_is_route_helper(func, local_helpers) =>
        {
            remove_shadowed_helper_function_binding(func, bindings);
        }
        Statement::ClassDeclaration(class) => {
            remove_shadowed_helper_class_binding(class, bindings);
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(var_decl) => {
                remove_shadowed_helper_var_bindings(var_decl, bindings, local_helpers);
            }
            oxc_ast::ast::Declaration::FunctionDeclaration(func)
                if !function_declaration_is_route_helper(func, local_helpers) =>
            {
                remove_shadowed_helper_function_binding(func, bindings);
            }
            oxc_ast::ast::Declaration::ClassDeclaration(class) => {
                remove_shadowed_helper_class_binding(class, bindings);
            }
            _ => {}
        },
        _ => {}
    }
}

fn function_declaration_is_route_helper(
    func: &oxc_ast::ast::Function<'_>,
    local_helpers: &HashSet<String>,
) -> bool {
    func.id
        .as_ref()
        .is_some_and(|id| local_helpers.contains(id.name.as_str()))
}

fn collect_scope_helper_bindings(
    stmts: &[Statement<'_>],
    bindings: &mut RouteHelperBindings,
    local_helpers: &HashSet<String>,
) {
    for stmt in stmts {
        register_helper_bindings_from_statement(stmt, bindings, local_helpers);
    }
}

/// A `var` in a block still replaces the helper after the block.
fn collect_var_helper_bindings_for_scope(
    stmts: &[Statement<'_>],
    helper_bindings: &mut RouteHelperBindings,
    local_helpers: &HashSet<String>,
) {
    for stmt in stmts {
        if let Statement::VariableDeclaration(var_decl) = stmt {
            if var_decl.kind == VariableDeclarationKind::Var {
                remove_shadowed_helper_var_bindings(var_decl, helper_bindings, local_helpers);
            }
        }
    }
}
