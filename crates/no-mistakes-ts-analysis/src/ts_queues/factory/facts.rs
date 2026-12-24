/// One call of the queue factory in a definition file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueDefinition {
    pub line: u32,
    /// `None` when the call is inside another call, whose name is not read.
    /// `<unknown>` when the name argument is not a string that can be read.
    pub name: Option<String>,
}

/// The line of the first factory call and the first name read from one.
pub fn find_queue_factory_facts(
    source: &str,
    factory_specifier: &str,
    factory_function: &str,
) -> (Option<u32>, Option<String>) {
    let allocator = Allocator::default();
    let ret = no_mistakes_ts_facts::ast::parse(
        Path::new("queue-factory.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    let queues = find_queue_definitions_from_program(
        &ret.program,
        source,
        factory_specifier,
        factory_function,
    );
    (
        queues.first().map(|queue| queue.line),
        queues.into_iter().find_map(|queue| queue.name),
    )
}

/// Every factory call of a parsed definition file, in source order.
pub fn find_queue_definitions_from_program(
    program: &Program<'_>,
    source: &str,
    factory_specifier: &str,
    factory_function: &str,
) -> Vec<QueueDefinition> {
    let walk = FactoryWalk {
        source,
        bindings: collect_factory_import_bindings(program),
        const_strings: collect_const_string_bindings(&program.body),
        specifier: factory_specifier,
        function: factory_function,
    };
    let mut queues = Vec::new();
    for stmt in &program.body {
        factory_facts_in_stmt(stmt, &walk, &mut queues);
    }
    queues
}

struct FactoryWalk<'a> {
    source: &'a str,
    bindings: HashMap<String, (String, String)>,
    const_strings: HashMap<String, String>,
    specifier: &'a str,
    function: &'a str,
}

fn collect_factory_import_bindings(program: &Program<'_>) -> HashMap<String, (String, String)> {
    let mut bindings = HashMap::new();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import_decl) = stmt else {
            continue;
        };
        let Some(specifiers) = &import_decl.specifiers else {
            continue;
        };
        let src = no_mistakes_ts_facts::ast::js_literal(&import_decl.source);
        for specifier in specifiers {
            let ImportDeclarationSpecifier::ImportSpecifier(spec) = specifier else {
                continue;
            };
            bindings.insert(
                spec.local.name.as_str().to_string(),
                (src.to_string(), module_export_name_str(&spec.imported)),
            );
        }
    }
    bindings
}

fn collect_const_string_bindings(stmts: &[Statement<'_>]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for stmt in stmts {
        let var_decl = match stmt {
            Statement::VariableDeclaration(v) => v,
            Statement::ExportDeclaration(e) => {
                if let oxc_ast::ast::Declaration::VariableDeclaration(v) = &e.declaration {
                    v
                } else {
                    continue;
                }
            }
            _ => continue,
        };
        if var_decl.kind != oxc_ast::ast::VariableDeclarationKind::Const {
            continue;
        }
        for decl in &var_decl.declarations {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &decl.id else {
                continue;
            };
            if let Some(Expression::StringLiteral(s)) = &decl.init {
                map.insert(
                    id.name.as_str().to_string(),
                    no_mistakes_ts_facts::ast::js_literal(s).into_owned(),
                );
            }
        }
    }
    map
}

fn factory_facts_in_stmt(
    stmt: &Statement<'_>,
    walk: &FactoryWalk<'_>,
    queues: &mut Vec<QueueDefinition>,
) {
    match stmt {
        Statement::ExpressionStatement(e) => factory_facts_in_expr(&e.expression, walk, queues),
        Statement::VariableDeclaration(v) => {
            factory_facts_in_var_decls(&v.declarations, walk, queues);
        }
        Statement::ExportDeclaration(e) => {
            if let oxc_ast::ast::Declaration::VariableDeclaration(v) = &e.declaration {
                factory_facts_in_var_decls(&v.declarations, walk, queues);
            }
        }
        _ => {}
    }
}

fn factory_facts_in_var_decls(
    declarations: &[oxc_ast::ast::VariableDeclarator<'_>],
    walk: &FactoryWalk<'_>,
    queues: &mut Vec<QueueDefinition>,
) {
    for init in declarations.iter().filter_map(|decl| decl.init.as_ref()) {
        factory_facts_in_expr(init, walk, queues);
    }
}

fn factory_facts_in_expr(
    expr: &Expression<'_>,
    walk: &FactoryWalk<'_>,
    queues: &mut Vec<QueueDefinition>,
) {
    match expr {
        Expression::CallExpression(call) => queues.extend(factory_facts_in_call(call, walk)),
        Expression::TSAsExpression(ts_as) => {
            factory_facts_in_expr(&ts_as.expression, walk, queues);
        }
        Expression::TSNonNullExpression(ts_nn) => {
            factory_facts_in_expr(&ts_nn.expression, walk, queues);
        }
        _ => {}
    }
}

fn factory_facts_in_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    walk: &FactoryWalk<'_>,
) -> Option<QueueDefinition> {
    if is_factory_callee(&call.callee, walk) {
        return Some(QueueDefinition {
            line: byte_offset_to_line(walk.source, call.span.start as usize),
            name: Some(resolve_queue_name(call, &walk.const_strings)),
        });
    }
    nested_factory_call_line(call, walk).map(|line| QueueDefinition { line, name: None })
}

fn is_factory_callee(callee: &Expression<'_>, walk: &FactoryWalk<'_>) -> bool {
    let Expression::Identifier(id) = callee else {
        return false;
    };
    walk.bindings
        .get(id.name.as_str())
        .is_some_and(|(src, imported)| src == walk.specifier && imported == walk.function)
}

fn nested_factory_call_line(
    call: &oxc_ast::ast::CallExpression<'_>,
    walk: &FactoryWalk<'_>,
) -> Option<u32> {
    call.arguments.iter().find_map(|arg| {
        let oxc_ast::ast::Argument::CallExpression(inner) = arg else {
            return None;
        };
        is_factory_callee(&inner.callee, walk)
            .then(|| byte_offset_to_line(walk.source, inner.span.start as usize))
    })
}
