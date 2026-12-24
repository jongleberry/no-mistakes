/// Parse `source` and return the queue name from a `createQueue(name, ...)` call.
/// Resolves top-level `const NAME = "..."` bindings when the first argument is an identifier.
/// Returns `Some("<unknown>")` when the call is found but the name cannot be statically resolved.
pub fn find_queue_name(
    source: &str,
    factory_specifier: &str,
    factory_function: &str,
) -> Option<String> {
    find_queue_factory_facts(source, factory_specifier, factory_function).1
}

/// Stands for a queue whose name argument cannot be read.
pub const UNKNOWN_QUEUE_NAME: &str = "<unknown>";

fn resolve_queue_name(
    call: &oxc_ast::ast::CallExpression<'_>,
    const_strings: &HashMap<String, String>,
) -> String {
    match call.arguments.first() {
        Some(oxc_ast::ast::Argument::StringLiteral(s)) => no_mistakes_ts_facts::ast::js_literal(s).into_owned(),
        Some(oxc_ast::ast::Argument::Identifier(id)) => const_strings
            .get(id.name.as_str())
            .cloned()
            .unwrap_or_else(|| UNKNOWN_QUEUE_NAME.to_string()),
        _ => UNKNOWN_QUEUE_NAME.to_string(),
    }
}

fn module_export_name_str(name: &ModuleExportName) -> String {
    no_mistakes_ts_facts::ast::module_export_name(name).into_owned()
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
