fn collect_from_expr(expr: &Expression, ctx: &SpawnContext<'_>, out: &mut Vec<SpawnEdge>) {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::CallExpression(call) => {
            if let Some((tagged, cwd)) = extract_bun_shell_chain(call, ctx.semantic) {
                let cmd = template_literal_text(&tagged.quasi);
                if let Some(entry) = resolve_entry_file_from_shell_inner(
                    &cmd,
                    cwd.as_deref(),
                    ctx.file_path,
                    ctx.root,
                    ctx.visible_files,
                ) {
                    out.push(SpawnEdge {
                        spawner: ctx.file_path.to_path_buf(),
                        entry,
                    });
                }
                for arg in &call.arguments {
                    if let Some(expr) = arg.as_expression() {
                        collect_from_expr(expr, ctx, out);
                    }
                }
                for expr in &tagged.quasi.expressions {
                    collect_from_expr(expr, ctx, out);
                }
                return;
            }
            if resolve_bun_callee(ctx.semantic, &call.callee, 0) == Some(BunCallee::Spawn) {
                if let Some(edge) = extract_bun_spawn_edge(call, ctx) {
                    out.push(edge);
                }
            } else if let Some(fn_name) = callee_name(&call.callee) {
                match fn_name {
                    "spawn" | "execFile" | "fork" => {
                        let entry = string_or_template_arg(&call.arguments, 0).and_then(|cmd| {
                            let cwd = extract_cwd_from_opts(&call.arguments, 2);
                            resolve_entry_file_inner(
                                &cmd,
                                cwd.as_deref(),
                                ctx.file_path,
                                ctx.root,
                                ctx.visible_files,
                            )
                        });
                        if let Some(entry) = entry {
                            out.push(SpawnEdge {
                                spawner: ctx.file_path.to_path_buf(),
                                entry,
                            });
                        }
                    }
                    "exec" => {
                        if let Some(cmd) = string_or_template_arg(&call.arguments, 0) {
                            let cwd = extract_cwd_from_opts(&call.arguments, 1);
                            if let Some(entry) = resolve_entry_file_from_shell_inner(
                                &cmd,
                                cwd.as_deref(),
                                ctx.file_path,
                                ctx.root,
                                ctx.visible_files,
                            ) {
                                out.push(SpawnEdge {
                                    spawner: ctx.file_path.to_path_buf(),
                                    entry,
                                });
                            }
                        }
                    }
                    "defineConfig" => extract_define_config_web_server(
                        call,
                        ctx.file_path,
                        ctx.root,
                        ctx.visible_files,
                        out,
                    ),
                    _ => {}
                }
            }
            for arg in &call.arguments {
                if let Some(expr) = arg.as_expression() {
                    collect_from_expr(expr, ctx, out);
                }
            }
            collect_from_expr(&call.callee, ctx, out);
        }
        Expression::TaggedTemplateExpression(tagged) => {
            if resolve_bun_callee(ctx.semantic, &tagged.tag, 0) == Some(BunCallee::Shell) {
                let cmd = template_literal_text(&tagged.quasi);
                if let Some(entry) = resolve_entry_file_from_shell_inner(
                    &cmd,
                    None,
                    ctx.file_path,
                    ctx.root,
                    ctx.visible_files,
                ) {
                    out.push(SpawnEdge {
                        spawner: ctx.file_path.to_path_buf(),
                        entry,
                    });
                }
            }
            for expr in &tagged.quasi.expressions {
                collect_from_expr(expr, ctx, out);
            }
        }
        Expression::AwaitExpression(a) => collect_from_expr(&a.argument, ctx, out),
        Expression::ArrowFunctionExpression(a) => {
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
        Expression::ObjectExpression(obj) => {
            for prop in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = prop {
                    if matches!(&p.key, PropertyKey::StaticIdentifier(id) if id.name.as_str() == "webServer")
                    {
                        extract_web_server(
                            &p.value,
                            ctx.file_path,
                            ctx.root,
                            ctx.visible_files,
                            out,
                        );
                    } else {
                        collect_from_expr(&p.value, ctx, out);
                    }
                }
            }
        }
        _ => {}
    }
}
