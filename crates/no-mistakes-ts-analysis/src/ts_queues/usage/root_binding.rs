use oxc_ast::ast::{Expression, IdentifierReference};

/// The binding that `member` belongs to: `list` in `list.push`, also through
/// more members, as in `registry.jobs.set`, and through chained methods. With
/// it the name of its member, `jobs`, unless a call or a computed key hides it.
pub(super) fn root_binding<'b, 'a>(
    member: &'b Expression<'a>,
) -> Option<(&'b IdentifierReference<'a>, Option<String>)> {
    let mut member = member.get_member_expr()?;
    let mut called = false;
    loop {
        member = match member.object().get_inner_expression() {
            Expression::Identifier(identifier) => {
                let name = member.static_property_name().filter(|_| !called);
                let name = name.and_then(|name| name.as_str());
                return Some((identifier, name.map(str::to_string)));
            }
            Expression::CallExpression(call) => {
                called = true;
                call.callee.get_inner_expression().as_member_expression()?
            }
            other => other.as_member_expression()?,
        };
    }
}
