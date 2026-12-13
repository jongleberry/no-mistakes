impl ImportCollector {
    fn predeclare_module_sql_tag_aliases(&mut self, program: &Program<'_>) {
        if !self.collect_per_item_calls || self.bounded_domains.sql_tags.is_empty() {
            return;
        }
        let aliases = collect_module_sql_tag_aliases(program, &self.bounded_domains.sql_tags);
        if aliases.is_empty() {
            return;
        }
        let passive = collect_passive_module_bindings(program);
        for (alias, decl_start) in aliases {
            let tainted = compute_tdz_tainted_spans(program, &passive, decl_start);
            self.bounded_domains
                .module_sql_tag_aliases
                .insert(alias, tainted);
        }
    }
}

struct PassiveModuleBinding<'a> {
    name: &'a str,
    span: oxc_span::Span,
    statement: &'a Statement<'a>,
}

fn statement_var_decl<'a>(statement: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    match statement {
        Statement::VariableDeclaration(decl) => Some(decl.as_ref()),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(decl) => Some(decl.as_ref()),
            _ => None,
        },
        _ => None,
    }
}

fn collect_module_sql_tag_aliases(
    program: &Program<'_>,
    sql_tags: &FxHashSet<String>,
) -> Vec<(String, u32)> {
    let mut aliases = Vec::new();
    let mut known: FxHashSet<&str> = sql_tags.iter().map(String::as_str).collect();
    for statement in &program.body {
        let Some(decl) =
            statement_var_decl(statement).filter(|d| d.kind == VariableDeclarationKind::Const)
        else {
            continue;
        };
        for declarator in &decl.declarations {
            let Some(name) = binding_identifier_name(&declarator.id) else {
                continue;
            };
            let Some(Expression::Identifier(source)) = declarator
                .init
                .as_ref()
                .map(|init| crate::syntax_helpers::unwrap_ts_wrappers(init))
            else {
                continue;
            };
            if known.contains(source.name.as_str()) {
                known.insert(name);
                aliases.push((name.to_string(), declarator.span.start));
            }
        }
    }
    aliases
}

fn collect_passive_module_bindings<'a>(program: &'a Program<'a>) -> Vec<PassiveModuleBinding<'a>> {
    let mut bindings = Vec::new();
    for statement in &program.body {
        if let Some(func) = statement_function_decl(statement) {
            if let Some(id) = &func.id {
                bindings.push(PassiveModuleBinding {
                    name: id.name.as_str(),
                    span: func.span,
                    statement,
                });
            }
        } else if let Some(decl) = statement_var_decl(statement) {
            for declarator in &decl.declarations {
                if declarator.init.as_ref().is_none_or(is_passive_module_init) {
                    if let Some(name) = binding_identifier_name(&declarator.id) {
                        bindings.push(PassiveModuleBinding {
                            name,
                            span: declarator.span,
                            statement,
                        });
                    }
                }
            }
        }
    }
    bindings
}

fn statement_function_decl<'a>(statement: &'a Statement<'a>) -> Option<&'a Function<'a>> {
    match statement {
        Statement::FunctionDeclaration(func) => Some(func.as_ref()),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::FunctionDeclaration(func) => Some(func.as_ref()),
            _ => None,
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                Some(func.as_ref())
            }
            _ => None,
        },
        _ => None,
    }
}

fn compute_tdz_tainted_spans<'a>(
    program: &'a Program<'a>,
    passive: &[PassiveModuleBinding<'a>],
    decl_start: u32,
) -> Vec<oxc_span::Span> {
    let mut tainted_spans = Vec::new();
    let mut tainted_names = FxHashSet::default();
    for statement in &program.body {
        if statement.span().start >= decl_start {
            break;
        }
        if is_passive_top_level_statement(statement) {
            continue;
        }
        tainted_spans.push(statement.span());
        collect_identifier_refs(statement, &mut tainted_names);
    }
    let mut expanded = FxHashSet::default();
    loop {
        let mut changed = false;
        for binding in passive {
            if tainted_names.contains(binding.name) && expanded.insert(binding.span.start) {
                tainted_spans.push(binding.span);
                collect_identifier_refs(binding.statement, &mut tainted_names);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    tainted_spans
}
