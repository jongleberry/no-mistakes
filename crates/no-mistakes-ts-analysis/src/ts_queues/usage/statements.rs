fn scan_stmt(
    stmt: &Statement,
    source: &str,
    processors: &ProcessorModules,
    usage: &mut QueueUsage,
) {
    match stmt {
        Statement::ExpressionStatement(s) => {
            scan_expr(&s.expression, source, processors, usage);
        }
        Statement::VariableDeclaration(v) => {
            for decl in &v.declarations {
                if let Some(init) = &decl.init {
                    scan_expr(init, source, processors, usage);
                }
            }
        }
        Statement::ExportDeclaration(e) => {
                match &e.declaration {
                    oxc_ast::ast::Declaration::VariableDeclaration(v) => {
                        for d in &v.declarations {
                            if let Some(init) = &d.init {
                                scan_expr(init, source, processors, usage);
                            }
                        }
                    }
                    oxc_ast::ast::Declaration::FunctionDeclaration(f) => {
                        scan_function_body(f.body.as_deref(), source, processors, usage);
                    }
                    _ => {}
                }
        }
        Statement::ReturnStatement(r) => {
            if let Some(expr) = &r.argument {
                scan_expr(expr, source, processors, usage);
            }
        }
        Statement::BlockStatement(b) => {
            for s in &b.body {
                scan_stmt(s, source, processors, usage);
            }
        }
        Statement::FunctionDeclaration(f) => {
            scan_function_body(f.body.as_deref(), source, processors, usage);
        }
        Statement::IfStatement(i) => {
            scan_stmt(&i.consequent, source, processors, usage);
            if let Some(alt) = &i.alternate {
                scan_stmt(alt, source, processors, usage);
            }
        }
        Statement::TryStatement(t) => {
            for s in &t.block.body {
                scan_stmt(s, source, processors, usage);
            }
            if let Some(handler) = &t.handler {
                scan_statements(&handler.body.body, source, processors, usage);
            }
        }
        _ => {}
    }
}

fn scan_statements(
    statements: &[Statement],
    source: &str,
    processors: &ProcessorModules,
    usage: &mut QueueUsage,
) {
    for stmt in statements {
        scan_stmt(stmt, source, processors, usage);
    }
}

fn scan_function_body(
    body: Option<&FunctionBody>,
    source: &str,
    processors: &ProcessorModules,
    usage: &mut QueueUsage,
) {
    if let Some(body) = body {
        scan_statements(&body.statements, source, processors, usage);
    }
}
