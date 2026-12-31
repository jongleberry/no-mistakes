fn collect_import_bindings<'a>(stmts: &[Statement<'a>]) -> RouterBindings<'a> {
    let mut bindings = RouterBindings::default();
    for stmt in stmts {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind == oxc_ast::ast::ImportOrExportKind::Value {
            let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
            if source.as_ref() == "@playwright/test" {
                bindings.playwright_test = true;
                for specifier in import.specifiers.iter().flatten() {
                    match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(spec)
                            if no_mistakes_ts_facts::ast::module_export_name(&spec.imported)
                                .as_ref()
                                == "request" =>
                        {
                            insert_shared(
                                &mut bindings.playwright_request_factory,
                                spec.local.name.as_str(),
                            );
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                            insert_shared(
                                &mut bindings.playwright_namespaces,
                                spec.local.name.as_str(),
                            );
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                            insert_shared(
                                &mut bindings.playwright_namespaces,
                                spec.local.name.as_str(),
                            );
                        }
                        _ => {}
                    }
                }
            } else if source.as_ref() == "axios" {
                for specifier in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = specifier {
                        insert_shared(&mut bindings.axios, default.local.name.as_str());
                    }
                }
            }
        }
        if no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref() != "next/navigation" {
            mark_shadowed_fetch_import(import, &mut bindings);
            continue;
        }
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        for specifier in specifiers {
            let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier else {
                continue;
            };
            if no_mistakes_ts_facts::ast::module_export_name(&specifier.imported).as_ref()
                == "redirect"
            {
                insert_shared(&mut bindings.redirects, specifier.local.name.as_str());
            }
        }
    }
    bindings
}

fn mark_shadowed_fetch_import(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    bindings: &mut RouterBindings<'_>,
) {
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for specifier in specifiers {
        match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(specifier)
                if specifier.local.name.as_str() == "fetch" =>
            {
                bindings.fetch_shadowed = true;
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier)
                if specifier.local.name.as_str() == "fetch" =>
            {
                bindings.fetch_shadowed = true;
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier)
                if specifier.local.name.as_str() == "fetch" =>
            {
                bindings.fetch_shadowed = true;
            }
            _ => {}
        }
    }
}

fn register_router_bindings_from_statement<'a>(
    stmt: &Statement<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    match stmt {
        Statement::VariableDeclaration(var_decl) => {
            collect_router_bindings_from_var_decl(var_decl, bindings);
        }
        Statement::FunctionDeclaration(func) => {
            remove_shadowed_function_binding(func, bindings);
        }
        Statement::ClassDeclaration(class) => {
            remove_shadowed_class_binding(class, bindings);
        }
        Statement::ForStatement(for_stmt) => match &for_stmt.init {
            Some(ForStatementInit::VariableDeclaration(var_decl))
                if var_decl.kind == VariableDeclarationKind::Var =>
            {
                collect_router_bindings_from_var_decl(var_decl, bindings);
            }
            _ => {}
        },
        Statement::ForInStatement(for_stmt) => {
            collect_for_statement_left_var_bindings(&for_stmt.left, bindings);
        }
        Statement::ForOfStatement(for_stmt) => {
            collect_for_statement_left_var_bindings(&for_stmt.left, bindings);
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(var_decl) => {
                collect_router_bindings_from_var_decl(var_decl, bindings);
            }
            oxc_ast::ast::Declaration::FunctionDeclaration(func) => {
                remove_shadowed_function_binding(func, bindings);
            }
            oxc_ast::ast::Declaration::ClassDeclaration(class) => {
                remove_shadowed_class_binding(class, bindings);
            }
            _ => {}
        },
        _ => {}
    }
}

fn collect_scope_router_bindings<'a>(stmts: &[Statement<'a>], bindings: &mut RouterBindings<'a>) {
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(var_decl) => {
                collect_router_bindings_from_var_decl(var_decl, bindings);
            }
            Statement::FunctionDeclaration(func) => {
                remove_shadowed_function_binding(func, bindings);
            }
            Statement::ClassDeclaration(class) => {
                remove_shadowed_class_binding(class, bindings);
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                oxc_ast::ast::Declaration::VariableDeclaration(var_decl) => {
                    collect_router_bindings_from_var_decl(var_decl, bindings);
                }
                oxc_ast::ast::Declaration::FunctionDeclaration(func) => {
                    remove_shadowed_function_binding(func, bindings);
                }
                oxc_ast::ast::Declaration::ClassDeclaration(class) => {
                    remove_shadowed_class_binding(class, bindings);
                }
                _ => {}
            },
            _ => {}
        }
    }
}
