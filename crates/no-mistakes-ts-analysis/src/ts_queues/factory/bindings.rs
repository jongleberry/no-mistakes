/// `(declared binding, queue name)` for each top-level
/// `const binding = <factory>(name)`, so that a file that declares several
/// queues keeps all of them.
pub fn find_queue_bindings_from_program(
    program: &Program<'_>,
    factory_specifier: &str,
    factory_function: &str,
) -> Vec<(String, String)> {
    let walk = FactoryWalk {
        source: "",
        bindings: collect_factory_import_bindings(program),
        const_strings: collect_const_string_bindings(&program.body),
        specifier: factory_specifier,
        function: factory_function,
    };
    let declarations = program.body.iter().filter_map(|statement| match statement {
        Statement::VariableDeclaration(variables) => Some(variables),
        Statement::ExportDeclaration(export) => match &export.declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(variables) => Some(variables),
            _ => None,
        },
        _ => None,
    });
    declarations
        .flat_map(|variables| &variables.declarations)
        .filter_map(|declarator| {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(binding) = &declarator.id else {
                return None;
            };
            let name = factory_facts_in_expr(declarator.init.as_ref()?, &walk).1?;
            Some((binding.name.to_string(), name))
        })
        .collect()
}
