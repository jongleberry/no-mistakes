impl ImportCollector {
    fn predeclare_module_sql_tag_aliases(&mut self, program: &Program<'_>) {
        if !self.collect_per_item_calls || self.bounded_domains.sql_tags.is_empty() {
            return;
        }
        let aliases = collect_module_sql_tag_aliases(program, &self.bounded_domains.sql_tags);
        if aliases.is_empty() {
            return;
        }
        let (bindings, local_vars) = collect_module_bindings(program);
        for (alias, decl_start) in aliases {
            let tainted = compute_tdz_tainted_spans(program, &bindings, &local_vars, decl_start);
            self.bounded_domains
                .module_sql_tag_aliases
                .insert(alias, tainted);
        }
    }
}

struct ModuleBinding<'a> {
    name: &'a str,
    span: oxc_span::Span,
    node: ModuleBindingNode<'a>,
}

#[derive(Clone, Copy)]
enum ModuleBindingNode<'a> {
    Function(&'a Function<'a>),
    Class(&'a oxc_ast::ast::Class<'a>),
    Declarator(&'a VariableDeclarator<'a>),
    Expression(&'a Expression<'a>),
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

fn statement_class_decl<'a>(statement: &'a Statement<'a>) -> Option<&'a oxc_ast::ast::Class<'a>> {
    match statement {
        Statement::ClassDeclaration(class) => Some(class.as_ref()),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(class) => Some(class.as_ref()),
            _ => None,
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            oxc_ast::ast::ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                Some(class.as_ref())
            }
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

fn collect_module_bindings<'a>(
    program: &'a Program<'a>,
) -> (Vec<ModuleBinding<'a>>, FxHashSet<&'a str>) {
    let mut bindings = Vec::new();
    let mut local_vars = FxHashSet::default();
    for statement in &program.body {
        if let Some(func) = statement_function_decl(statement) {
            if let Some(id) = &func.id {
                bindings.push(ModuleBinding {
                    name: id.name.as_str(),
                    span: func.span,
                    node: ModuleBindingNode::Function(func),
                });
            }
        } else if let Some(class) = statement_class_decl(statement) {
            if let Some(id) = &class.id {
                bindings.push(ModuleBinding {
                    name: id.name.as_str(),
                    span: class.span,
                    node: ModuleBindingNode::Class(class),
                });
            }
        } else if let Some(decl) = statement_var_decl(statement) {
            for declarator in &decl.declarations {
                if let Some(name) = binding_identifier_name(&declarator.id) {
                    local_vars.insert(name);
                    bindings.push(ModuleBinding {
                        name,
                        span: declarator.span,
                        node: ModuleBindingNode::Declarator(declarator),
                    });
                }
            }
        } else if let Statement::ExpressionStatement(expr) = statement {
            if let Some((name, rhs)) = local_assign_rhs(&expr.expression, &local_vars) {
                bindings.push(ModuleBinding {
                    name,
                    span: expr.span,
                    node: ModuleBindingNode::Expression(rhs),
                });
            }
        }
    }
    (bindings, local_vars)
}

fn compute_tdz_tainted_spans<'a>(
    program: &'a Program<'a>,
    bindings: &[ModuleBinding<'a>],
    local_vars: &FxHashSet<&str>,
    decl_start: u32,
) -> Vec<oxc_span::Span> {
    let mut tainted_spans = Vec::new();
    let mut tainted_names = FxHashSet::default();
    let mut tdz = TdzCollector {
        saw_this: false,
        spans: &mut tainted_spans,
        names: &mut tainted_names,
    };
    for statement in &program.body {
        if statement.span().start >= decl_start {
            break;
        }
        tdz.visit_statement(statement, local_vars, decl_start);
    }
    let mut expanded = FxHashSet::default();
    loop {
        let mut changed = false;
        for binding in bindings {
            // A later assignment cannot supply a callback invoked before initialization.
            if binding.span.start >= decl_start && matches!(binding.node, ModuleBindingNode::Expression(_)) {
                continue;
            }
            if tainted_names.contains(binding.name) && expanded.insert(binding.span.start) {
                tainted_spans.push(binding.span);
                collect_binding_refs(binding.node, &mut tainted_names);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    tainted_spans
}
