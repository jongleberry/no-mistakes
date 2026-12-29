use super::{assignment_targets::assignment_target_names, paths::static_string, ResourceVisitor};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::ast::{
    Argument, BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Program,
    Statement,
};

fn reader_names<'a>(program: &'a Program<'_>) -> Vec<&'a str> {
    let mut aliases = Vec::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if !import.import_kind.is_value()
            || !matches!(js_literal(&import.source).as_ref(), "node:fs" | "fs")
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier else {
                continue;
            };
            if named.import_kind.is_value() && module_export_name(&named.imported) == "readFileSync"
            {
                aliases.push(named.local.name.as_str());
            }
        }
    }
    aliases
}

/// Report direct module-level UTF-8 reads by initializer span. The caller owns
/// file selection and loading. A URL alone does not prove a text read.
pub fn module_text_reads(program: &Program<'_>, mut record: impl FnMut(u32, (u32, u32), &str)) {
    let readers = reader_names(program);
    if readers.is_empty() {
        return;
    }
    let mut visitor = ResourceVisitor::default();
    for statement in &program.body {
        if let Statement::ImportDeclaration(import) = statement {
            visitor.register_import(import);
        }
    }
    visitor.predeclare_statement_bindings(&program.body);
    visitor.predeclare_var_bindings_in_statements(&program.body);
    if visitor.is_shadowed("URL") || visitor.binding("URL").is_some() {
        return;
    }
    for statement in &program.body {
        let declaration = match statement {
            Statement::ExpressionStatement(expr) => {
                if let Expression::AssignmentExpression(assignment) =
                    expr.expression.get_inner_expression()
                {
                    for name in assignment_target_names(&assignment.left) {
                        visitor.invalidate_binding(&name);
                    }
                }
                continue;
            }
            Statement::VariableDeclaration(var) => var,
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(var) = &export.declaration else {
                    continue;
                };
                var
            }
            _ => continue,
        };
        if !declaration.kind.is_const() {
            continue;
        }
        for item in &declaration.declarations {
            let (
                BindingPattern::BindingIdentifier(binding),
                Some(Expression::CallExpression(call)),
            ) = (&item.id, &item.init)
            else {
                continue;
            };
            let Expression::Identifier(name) = &call.callee else {
                continue;
            };
            if !readers.contains(&name.name.as_str()) || visitor.is_shadowed(name.name.as_str()) {
                continue;
            }
            let [Argument::NewExpression(url), encoding] = call.arguments.as_slice() else {
                continue;
            };
            if !matches!(static_string(encoding).as_deref(), Some("utf8" | "utf-8")) {
                continue;
            }
            if let Some(path) = visitor.static_new_module_url(url) {
                record(
                    call.span.start,
                    (binding.span.start, binding.span.end),
                    &path.value,
                );
            }
        }
    }
}
