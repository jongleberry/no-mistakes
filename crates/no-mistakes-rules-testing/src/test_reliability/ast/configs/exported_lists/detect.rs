use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Declaration, Expression, Program, Statement};

/// Fast syntactic check for whether a module may export a local project list
/// or alias to one. Pure `export ... from` / `export *` barrels return false
/// so they skip semantic construction.
pub fn has_local_project_list_exports(program: &Program<'_>) -> bool {
    program.body.iter().any(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression().is_some(),
        Statement::TSExportAssignment(_) => true,
        Statement::ExportNamedDeclaration(export) => {
            !export.export_kind.is_type() && !export.specifiers.is_empty()
        }
        Statement::ExportDeclaration(export) => has_const_list_decl(&export.declaration),
        Statement::ExpressionStatement(s) => is_module_exports_assign(&s.expression),
        _ => false,
    })
}

fn has_const_list_decl(declaration: &Declaration<'_>) -> bool {
    let Declaration::VariableDeclaration(decl) = declaration else {
        return false;
    };
    decl.kind.is_const()
        && decl.declarations.iter().any(|b| {
            b.id.is_binding_identifier()
                && b.init.as_ref().is_some_and(|i| {
                    matches!(
                        unwrap_ts_wrappers(i),
                        Expression::ArrayExpression(_)
                            | Expression::ConditionalExpression(_)
                            | Expression::Identifier(_)
                    )
                })
        })
}

fn is_module_exports_assign(expr: &Expression<'_>) -> bool {
    let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let AssignmentTarget::StaticMemberExpression(m) = &assign.left else {
        return false;
    };
    m.property.name == "exports"
        && matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id) if id.name == "module")
}
