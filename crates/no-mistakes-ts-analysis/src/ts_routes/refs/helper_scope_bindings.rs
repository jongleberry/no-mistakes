/// `own_declarations` names the helpers a statement may declare without hiding
/// them. Only a program statement declares a helper, so nested scopes pass none.
fn register_helper_bindings_from_statement(
    stmt: &Statement<'_>,
    bindings: &mut RouteHelperBindings,
    own_declarations: &HashSet<String>,
) {
    match stmt {
        Statement::VariableDeclaration(var_decl) => {
            remove_shadowed_helper_var_bindings(var_decl, bindings, own_declarations);
        }
        Statement::FunctionDeclaration(func)
            if !function_declaration_is_route_helper(func, own_declarations) =>
        {
            remove_shadowed_helper_function_binding(func, bindings);
        }
        Statement::ClassDeclaration(class) => {
            remove_shadowed_helper_class_binding(class, bindings);
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(var_decl) => {
                remove_shadowed_helper_var_bindings(var_decl, bindings, own_declarations);
            }
            oxc_ast::ast::Declaration::FunctionDeclaration(func)
                if !function_declaration_is_route_helper(func, own_declarations) =>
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
    own_declarations: &HashSet<String>,
) -> bool {
    func.id
        .as_ref()
        .is_some_and(|id| own_declarations.contains(id.name.as_str()))
}

/// Hoists the declarations of a nested scope.
fn collect_scope_helper_bindings(stmts: &[Statement<'_>], bindings: &mut RouteHelperBindings) {
    for stmt in stmts {
        register_helper_bindings_from_statement(stmt, bindings, &HashSet::new());
    }
}

/// A `var` in a block still replaces the helper after the block.
fn collect_var_helper_bindings_for_scope(
    stmts: &[Statement<'_>],
    helper_bindings: &mut RouteHelperBindings,
) {
    for stmt in stmts {
        if let Statement::VariableDeclaration(var_decl) = stmt {
            if var_decl.kind == VariableDeclarationKind::Var {
                remove_shadowed_helper_var_bindings(var_decl, helper_bindings, &HashSet::new());
            }
        }
    }
}
