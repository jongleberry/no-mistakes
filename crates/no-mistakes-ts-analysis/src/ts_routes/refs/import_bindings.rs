fn collect_import_bindings<'a>(stmts: &[Statement<'a>]) -> RouterBindings<'a> {
    let mut bindings = RouterBindings::default();
    for stmt in stmts {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
        if matches!(source.as_ref(), "@playwright/test" | "playwright/test") {
            collect_playwright_import_bindings(import, &mut bindings);
        } else if import.import_kind == oxc_ast::ast::ImportOrExportKind::Value
            && !matches!(
                source.as_ref(),
                "vitest" | "node:test" | "bun:test" | "jest" | "@jest/globals"
            )
        {
            for spec in import.specifiers.iter().flatten() {
                match spec {
                    ImportDeclarationSpecifier::ImportSpecifier(spec)
                        if spec.import_kind == oxc_ast::ast::ImportOrExportKind::Value =>
                    {
                        let imported =
                            no_mistakes_ts_facts::ast::module_export_name(&spec.imported);
                        let local = spec.local.name.as_str();
                        if source.starts_with('.') || imported.as_ref() == "test" || local == "test" {
                            insert_shared_map(
                                &mut bindings.playwright_tests,
                                local,
                                PlaywrightTestOrigin::Imported {
                                    source: source.to_string(),
                                    imported: imported.to_string(),
                                },
                            );
                        }
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(spec)
                        if source.starts_with('.') || spec.local.name.as_str() == "test" =>
                    {
                        insert_shared_map(
                            &mut bindings.playwright_tests,
                            spec.local.name.as_str(),
                            PlaywrightTestOrigin::Imported {
                                source: source.to_string(),
                                imported: "default".to_string(),
                            },
                        );
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                        insert_shared_map(
                            &mut bindings.playwright_namespaces,
                            spec.local.name.as_str(),
                            PlaywrightTestOrigin::Imported {
                                source: source.to_string(),
                                imported: "test".into(),
                            },
                        );
                    }
                    _ => {}
                }
            }
            if source.as_ref() == "axios" {
                for specifier in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = specifier {
                        insert_shared(&mut bindings.axios, default.local.name.as_str());
                    }
                }
            }
        } else if import.import_kind == oxc_ast::ast::ImportOrExportKind::Value
            && source.as_ref() == "axios"
        {
            for specifier in import.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = specifier {
                    insert_shared(&mut bindings.axios, default.local.name.as_str());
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
    if import.import_kind != oxc_ast::ast::ImportOrExportKind::Value
        || is_real_fetch_package(no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref())
    {
        return;
    }
    for specifier in import.specifiers.iter().flatten() {
        let shadows = match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(s) => {
                s.import_kind == oxc_ast::ast::ImportOrExportKind::Value
                    && s.local.name.as_str() == "fetch"
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                s.local.name.as_str() == "fetch"
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                s.local.name.as_str() == "fetch"
            }
        };
        if shadows {
            bindings.fetch_shadowed = true;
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
        _ => register_playwright_hook_assignments_stmt(stmt, bindings),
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
