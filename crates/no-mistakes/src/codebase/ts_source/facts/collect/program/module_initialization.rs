use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Program, Statement,
};

/// Proves that evaluating the module body does no observable work of its own.
/// Static dependencies are handled separately through the resolved graph.
pub(super) fn is_inert(program: &Program<'_>) -> bool {
    program.body.iter().all(|statement| match statement {
        Statement::EmptyStatement(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::ExportNamedDeclaration(_) => true,
        Statement::ImportDeclaration(import) => {
            import.import_kind.is_type()
                || import
                    .specifiers
                    .as_ref()
                    .is_some_and(|specifiers| !specifiers.is_empty())
        }
        Statement::ExportDeclaration(export) => inert_declaration(&export.declaration),
        Statement::ExportDefaultDeclaration(export) => {
            matches!(
                export.declaration,
                ExportDefaultDeclarationKind::FunctionDeclaration(_)
                    | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
            ) || export
                .declaration
                .as_expression()
                .is_some_and(inert_initializer)
        }
        other => other.as_declaration().is_some_and(inert_declaration),
    })
}

fn inert_declaration(declaration: &Declaration<'_>) -> bool {
    match declaration {
        Declaration::FunctionDeclaration(_)
        | Declaration::TSTypeAliasDeclaration(_)
        | Declaration::TSInterfaceDeclaration(_) => true,
        Declaration::VariableDeclaration(declaration) => {
            !declaration.kind.is_using()
                && declaration.declarations.iter().all(|binding| {
                    matches!(binding.id, BindingPattern::BindingIdentifier(_))
                        && binding.init.as_ref().is_none_or(inert_initializer)
                })
        }
        _ => false,
    }
}

fn inert_initializer(expression: &Expression<'_>) -> bool {
    let expression = expression.get_inner_expression();
    expression.is_literal()
        || matches!(
            expression,
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        )
}
