use oxc_ast::ast::{Expression, IdentifierReference, MemberExpression};

/// [`member_binding`] of an expression that is a member.
pub(super) fn root_binding<'b, 'a>(
    expression: &'b Expression<'a>,
) -> Option<(&'b IdentifierReference<'a>, Vec<String>)> {
    member_binding(expression.get_member_expr()?)
}

/// The binding that `member` belongs to: `list` in `list.push`, also through
/// more members, as in `registry.jobs.set`, and through chained methods. With
/// it the path of the member, `jobs.set`, as far as it can be read: it ends
/// before a computed key, and a call anywhere in the chain hides it.
pub(super) fn member_binding<'b, 'a>(
    mut member: &'b MemberExpression<'a>,
) -> Option<(&'b IdentifierReference<'a>, Vec<String>)> {
    let mut called = false;
    let mut path = Vec::new();
    loop {
        // The names are collected from the end of the path to its start, so an
        // unreadable one drops everything that was collected after it.
        match member.static_property_name().and_then(|name| name.as_str()) {
            Some(name) => path.push(name.to_string()),
            None => path.clear(),
        }
        member = match member.object().get_inner_expression() {
            Expression::Identifier(identifier) => {
                path.reverse();
                path.retain(|_| !called);
                return Some((identifier, path));
            }
            Expression::CallExpression(call) => {
                called = true;
                call.callee.get_inner_expression().as_member_expression()?
            }
            other => other.as_member_expression()?,
        };
    }
}
