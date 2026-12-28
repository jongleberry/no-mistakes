use super::{overrides_project_page, Expression};
use oxc_ast::ast::{CallExpression, IdentifierReference};

pub(super) fn assigned_object<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let method = call.callee.get_inner_expression().as_member_expression()?;
    if method.static_property_name()?.as_str()? != "assign"
        || !method.object().is_specific_id("Object")
    {
        return None;
    }
    let mut args = call.arguments.iter();
    let Expression::Identifier(id) = args.next()?.as_expression()?.get_inner_expression() else {
        return None;
    };
    args.any(|arg| {
        let Some(Expression::ObjectExpression(obj)) =
            arg.as_expression().map(Expression::get_inner_expression)
        else {
            return true;
        };
        obj.properties.iter().any(|entry| {
            let super::ObjectPropertyKind::ObjectProperty(prop) = entry else {
                return true;
            };
            no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
                .as_deref()
                .is_none_or(overrides_project_page)
        })
    })
    .then_some(id)
}
