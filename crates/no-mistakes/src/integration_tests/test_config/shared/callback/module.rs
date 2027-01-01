use super::{walk, Bindings, CallExpression, Expression, Names, Statement, Visit};
use oxc_ast::ast::AssignmentTarget;

pub(in crate::integration_tests::test_config) fn module_changes<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    value: &'a Expression<'a>,
    bindings: &Bindings<'a>,
) -> bool {
    let functions = super::super::super::shared_project_arrays::top_level_function_bodies(program);
    let mut writes = Writes(Names::new(bindings, &functions, None));
    let mut held = Names::new(bindings, &functions, None);
    held.setup_value = true;
    held.visit_expression(value);
    if held.seen.is_empty() {
        return false;
    }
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
            writes.visit_statement(stmt);
        }
    }
    !writes.0.seen.is_disjoint(&held.seen)
}

struct Writes<'a, 'b>(Names<'a, 'b>);

impl<'a> Visit<'a> for Writes<'a, '_> {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        self.0.visit_assignment_target(target);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // Logging observes the list. Still inspect nested calls in the arguments.
        if matches!(&call.callee, Expression::StaticMemberExpression(member)
            if member.object.is_specific_id("console") && member.property.name == "log")
        {
            walk::walk_call_expression(self, call);
        } else {
            // A method can mutate its receiver, a helper its arguments or captures.
            self.0.visit_call_expression(call);
        }
    }
}

// A method on config.test.include can change that array without getting a
// reference to the config. Only skip it when it owns a distinct literal array.
pub(super) fn separate_value<'a>(expr: &'a Expression<'a>, bindings: &Bindings<'a>) -> bool {
    use super::super::{expression_value, property_expression_deep};
    if super::super::super::jest::ast::root_dir::evaluate_file(expr, bindings).is_some() {
        return true;
    }
    let Expression::StaticMemberExpression(field) = expr else {
        return false;
    };
    let Expression::StaticMemberExpression(test) = &field.object else {
        return false;
    };
    if field.property.name != "include" || test.property.name != "test" {
        return false;
    }
    let Expression::ObjectExpression(config) = expression_value(&test.object, bindings) else {
        return false;
    };
    let Some(Expression::ObjectExpression(options)) =
        property_expression_deep(config, "test", bindings)
    else {
        return false;
    };
    matches!(
        property_expression_deep(options, "include", bindings),
        Some(Expression::ArrayExpression(_))
    )
}
