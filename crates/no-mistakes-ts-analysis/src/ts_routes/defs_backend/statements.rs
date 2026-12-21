fn collect_from_statement(
    stmt: &Statement,
    source: &str,
    register_object: &str,
    register_object_in_scope: bool,
    const_strings: &mut HashMap<String, String>,
    results: &mut Vec<(String, u32)>,
) {
    match stmt {
        Statement::ExpressionStatement(expr_stmt) => {
            collect_from_expression(
                &expr_stmt.expression,
                source,
                register_object,
                register_object_in_scope,
                const_strings,
                results,
            );
        }
        Statement::VariableDeclaration(var_decl) => {
            record_var_decl_const_strings(var_decl, const_strings);
            let in_scope = register_object_in_scope
                && !var_decl
                    .declarations
                    .iter()
                    .any(|decl| binding_pattern_contains_name(&decl.id, register_object));
            for decl in &var_decl.declarations {
                if let Some(init) = &decl.init {
                    collect_from_expression(
                        init,
                        source,
                        register_object,
                        in_scope,
                        const_strings,
                        results,
                    );
                }
            }
        }
        Statement::BlockStatement(block) => {
            let in_scope =
                register_object_in_scope && !statements_shadow_name(&block.body, register_object);
            let mut block_consts = const_strings.clone();
            for s in &block.body {
                collect_from_statement(
                    s,
                    source,
                    register_object,
                    in_scope,
                    &mut block_consts,
                    results,
                );
            }
        }
        Statement::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                const_strings.remove(id.name.as_str());
            }
            collect_from_function_body(
                func,
                source,
                register_object,
                register_object_in_scope,
                const_strings,
                results,
            );
        }
        Statement::ClassDeclaration(class) => {
            if let Some(id) = &class.id {
                const_strings.remove(id.name.as_str());
            }
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(var_decl) => {
                record_var_decl_const_strings(var_decl, const_strings);
                let in_scope = register_object_in_scope
                    && !var_decl
                        .declarations
                        .iter()
                        .any(|decl| binding_pattern_contains_name(&decl.id, register_object));
                for d in &var_decl.declarations {
                    if let Some(init) = &d.init {
                        collect_from_expression(
                            init,
                            source,
                            register_object,
                            in_scope,
                            const_strings,
                            results,
                        );
                    }
                }
            }
            oxc_ast::ast::Declaration::FunctionDeclaration(func) => {
                collect_from_function_body(
                    func,
                    source,
                    register_object,
                    register_object_in_scope,
                    const_strings,
                    results,
                );
            }
            _ => {}
        },
        Statement::ExportDefaultDeclaration(export) => {
            if let Some(expr) = export.declaration.as_expression() {
                collect_from_expression(
                    expr,
                    source,
                    register_object,
                    register_object_in_scope,
                    const_strings,
                    results,
                );
            }
        }
        _ => {}
    }
}

fn collect_from_expression(
    expr: &Expression,
    source: &str,
    register_object: &str,
    register_object_in_scope: bool,
    const_strings: &HashMap<String, String>,
    results: &mut Vec<(String, u32)>,
) {
    if let Expression::CallExpression(call) = expr {
        if let Some(member) = call.callee.as_member_expression() {
            let prop = no_mistakes_ts_facts::ast::member_property_name(member);
            if prop.as_deref().is_some_and(|verb| HTTP_VERBS.contains(&verb)) {
                let line = byte_offset_to_line(source, call.span.start as usize);
                if register_object_in_scope {
                    if let Some(route_pattern) =
                        direct_route_arg(call, member.object(), register_object)
                            .or_else(|| extract_route_from_chain(member.object(), register_object))
                    {
                        results.push((route_pattern, line));
                    }
                }
            } else if register_object_in_scope && prop.as_deref() == Some("serve") {
                collect_bun_serve_routes(
                    call,
                    member.object(),
                    register_object,
                    source,
                    const_strings,
                    results,
                );
            }
            collect_from_expression(
                member.object(),
                source,
                register_object,
                register_object_in_scope,
                const_strings,
                results,
            );
        }
        collect_from_expression(
            &call.callee,
            source,
            register_object,
            register_object_in_scope,
            const_strings,
            results,
        );
        for arg in &call.arguments {
            if let Some(expr) = arg.as_expression() {
                collect_from_expression(
                    expr,
                    source,
                    register_object,
                    register_object_in_scope,
                    const_strings,
                    results,
                );
            }
        }
    }
}
