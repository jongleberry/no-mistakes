fn is_passive_top_level_statement(statement: &Statement<'_>) -> bool {
    if statement_function_decl(statement).is_some() {
        return true;
    }
    if let Some(decl) = statement_var_decl(statement) {
        return decl.declarations.iter().all(|d| {
            binding_identifier_name(&d.id).is_some()
                && d.init.as_ref().is_none_or(is_passive_module_init)
        });
    }
    matches!(
        statement,
        Statement::ImportDeclaration(_)
            | Statement::EmptyStatement(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportAllDeclaration(_)
    )
}

fn is_passive_module_init(expression: &Expression<'_>) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::Identifier(_) => true,
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|el| el.as_expression().is_some_and(is_passive_module_init)),
        _ => false,
    }
}

fn collect_identifier_refs<'a>(statement: &Statement<'a>, names: &mut FxHashSet<&'a str>) {
    struct RefCollector<'a, 'b> {
        names: &'b mut FxHashSet<&'a str>,
    }
    impl<'a> Visit<'a> for RefCollector<'a, '_> {
        fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
            self.names.insert(reference.name.as_str());
        }
        fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
    }
    let mut visitor = RefCollector { names };
    visitor.visit_statement(statement);
}
