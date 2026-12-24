use oxc_ast::ast::{Expression, IdentifierReference};

/// The binding whose method `callee` is: `list` in `list.push`, also through
/// more members, as in `registry.jobs.set`, and through chained methods.
pub(super) fn root_binding<'b, 'a>(
    callee: &'b Expression<'a>,
) -> Option<&'b IdentifierReference<'a>> {
    let mut object = callee
        .get_inner_expression()
        .as_member_expression()?
        .object();
    loop {
        object = match object.get_inner_expression() {
            Expression::Identifier(identifier) => return Some(identifier),
            Expression::CallExpression(call) => {
                call.callee.get_inner_expression().as_member_expression()?
            }
            other => other.as_member_expression()?,
        }
        .object();
    }
}
