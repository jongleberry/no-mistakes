use super::{Binding, Expression, KeyStatus, SuiteOptions};
use no_mistakes_playwright::playwright_urls::computed::literal;
use oxc_ast::ast::CallExpression;

pub(super) fn binding(mut call: &CallExpression<'_>, keys: &KeyStatus<'_>) -> Option<Binding> {
    if let Expression::Identifier(id) = call.callee.get_inner_expression() {
        let args = call
            .arguments
            .iter()
            .map(|arg| {
                let Expression::Identifier(name) = arg.as_expression()?.get_inner_expression()
                else {
                    return None;
                };
                Some(name.name.to_string())
            })
            .collect();
        return Some(Binding::Factory(id.name.to_string(), args));
    }
    let mut options = SuiteOptions::Inherit;
    loop {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        if member.static_property_name()?.as_str()? != "extend" {
            return None;
        }
        let layer = call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .map_or(SuiteOptions::Unknown, |value| literal(value, keys));
        options = super::super::inherit(options, layer);
        match member.object().get_inner_expression() {
            Expression::Identifier(id) => {
                return Some(Binding::Extended(id.name.to_string(), options))
            }
            Expression::StaticMemberExpression(root) => {
                let Expression::Identifier(namespace) = root.object.get_inner_expression() else {
                    return None;
                };
                return Some(Binding::ExtendedMember(
                    namespace.name.to_string(),
                    root.property.name.to_string(),
                    options,
                ));
            }
            Expression::CallExpression(inner) => call = inner,
            _ => return None,
        }
    }
}
