use super::{shared, Expression, Program};
use oxc_ast::ast::Statement;
use std::collections::BTreeSet;

pub(super) fn literal_additions(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    source: &str,
) -> bool {
    let mut found = false;
    for statement in &program.body {
        if statement.is_module_declaration() || shared::inert_statement(statement) {
            continue;
        }
        let Statement::ExpressionStatement(stmt) = statement else {
            return false;
        };
        let Expression::CallExpression(call) = &stmt.expression else {
            return false;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return false;
        };
        let Expression::Identifier(id) = &member.object else {
            return false;
        };
        if !names.contains(id.name.as_str())
            || !matches!(member.property.name.as_str(), "push" | "unshift")
            || !call.arguments.iter().all(|arg| {
                arg.as_expression()
                    .and_then(|v| shared::optional_string(v, source))
                    .is_some()
            })
        {
            return false;
        }
        found = true;
    }
    found
}
