fn collect_from_stmt(stmt: &Statement, ctx: &SpawnContext<'_>, out: &mut Vec<SpawnEdge>) {
    match stmt {
        Statement::ExpressionStatement(s) => collect_from_expr(&s.expression, ctx, out),
        Statement::VariableDeclaration(v) => {
            for decl in &v.declarations {
                if let Some(init) = decl.init.as_ref() {
                    collect_from_expr(init, ctx, out);
                }
            }
        }
        Statement::ReturnStatement(r) => {
            if let Some(arg) = r.argument.as_ref() {
                collect_from_expr(arg, ctx, out);
            }
        }
        Statement::BlockStatement(b) => {
            for s in &b.body {
                collect_from_stmt(s, ctx, out);
            }
        }
        Statement::FunctionDeclaration(f) => {
            if let Some(body) = &f.body {
                for s in &body.statements {
                    collect_from_stmt(s, ctx, out);
                }
            }
        }
        Statement::ExportDeclaration(e) => collect_from_export_named(e, ctx, out),
        Statement::ExportDefaultDeclaration(e) => {
            collect_from_export_default(&e.declaration, ctx, out);
        }
        Statement::IfStatement(i) => {
            collect_from_stmt(&i.consequent, ctx, out);
            if let Some(alt) = &i.alternate {
                collect_from_stmt(alt, ctx, out);
            }
        }
        Statement::TryStatement(t) => collect_from_try_stmt(t, ctx, out),
        Statement::WhileStatement(w) => collect_from_stmt(&w.body, ctx, out),
        Statement::ForStatement(f) => collect_from_stmt(&f.body, ctx, out),
        Statement::ForInStatement(f) => collect_from_stmt(&f.body, ctx, out),
        Statement::ForOfStatement(f) => collect_from_stmt(&f.body, ctx, out),
        _ => {}
    }
}

#[doc(hidden)]
pub fn collect_from_optional_expr(
    expr: Option<&Expression>,
    _source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
    out: &mut Vec<SpawnEdge>,
) {
    let ctx = SpawnContext {
        file_path,
        root,
        visible_files,
        semantic: None,
    };
    let _ = expr.map(|expr| collect_from_expr(expr, &ctx, out));
}

fn collect_from_export_default(
    kind: &oxc_ast::ast::ExportDefaultDeclarationKind,
    ctx: &SpawnContext<'_>,
    out: &mut Vec<SpawnEdge>,
) {
    match kind {
        oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
            if let Some(body) = &f.body {
                for s in &body.statements {
                    collect_from_stmt(s, ctx, out);
                }
            }
        }
        oxc_ast::ast::ExportDefaultDeclarationKind::ArrowFunctionExpression(a) => {
            if let Some(expression) = a.body.as_expression() {
                collect_from_expr(expression, ctx, out);
            } else {
                for s in no_mistakes_ts_facts::ast::arrow_function_body_statements(&a.body)
                    .unwrap_or_default()
                {
                    collect_from_stmt(s, ctx, out);
                }
            }
        }
        oxc_ast::ast::ExportDefaultDeclarationKind::CallExpression(call)
            if callee_name(&call.callee) == Some("defineConfig") =>
        {
            extract_define_config_web_server(call, ctx.file_path, ctx.root, ctx.visible_files, out);
        }
        _ => {}
    }
}
