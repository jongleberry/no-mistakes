use super::{
    overrides_project_page, Binding, Bindings, Expression, Program, Statement, SuiteOptions,
};

// Imported objects are observed after module initialization. A const binding
// does not freeze its properties. Follow direct writes to a known plain object.
pub(super) fn apply(program: &Program<'_>, bindings: &mut Bindings) {
    for statement in &program.body {
        let Statement::ExpressionStatement(stmt) = statement else {
            continue;
        };
        let Expression::AssignmentExpression(assignment) = stmt.expression.get_inner_expression()
        else {
            continue;
        };
        let Some(member) = assignment.left.as_member_expression() else {
            continue;
        };
        let Expression::Identifier(id) = member.object().get_inner_expression() else {
            continue;
        };
        let key = member.static_property_name().and_then(|name| name.as_str());
        if key.is_some_and(|name| !overrides_project_page(name)) {
            continue;
        }
        let Some(binding @ (Binding::Object(false) | Binding::Written(_))) =
            bindings.get_mut(id.name.as_str())
        else {
            continue;
        };
        let result = match (key, assignment.right.get_inner_expression()) {
            (Some("baseURL"), Expression::StringLiteral(value))
                if assignment.operator.is_assign()
                    && !matches!(binding, Binding::Written(SuiteOptions::Unknown)) =>
            {
                value.value.as_str().map_or(SuiteOptions::Unknown, |base| {
                    SuiteOptions::Base(base.to_owned())
                })
            }
            _ => SuiteOptions::Unknown,
        };
        *binding = Binding::Written(result);
    }
}
