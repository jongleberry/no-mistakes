use super::{Bindings, Expression, Names, Statement, Visit};
use oxc_ast::ast::AssignmentTarget;

pub(in crate::integration_tests::test_config) fn module_changes<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    value: &'a Expression<'a>,
    bindings: &Bindings<'a>,
) -> bool {
    let functions = super::super::super::shared_project_arrays::top_level_function_bodies(program);
    let mut exposed = Names::new(bindings, &functions, None);
    let mut returned = Names::new(bindings, &functions, None);
    returned.visit_expression(value);
    for stmt in &program.body {
        // Exporting the callback does not execute its body.
        if let Statement::ExpressionStatement(expr) = stmt {
            if let Expression::AssignmentExpression(assign) = &expr.expression {
                if matches!(&assign.left, AssignmentTarget::StaticMemberExpression(member)
                    if member.object.is_specific_id("module") && member.property.name == "exports")
                {
                    continue;
                }
            }
        }
        if !stmt.is_module_declaration() && !stmt.is_declaration() {
            exposed.visit_statement(stmt);
        }
    }
    !exposed.seen.is_disjoint(&returned.seen)
}
