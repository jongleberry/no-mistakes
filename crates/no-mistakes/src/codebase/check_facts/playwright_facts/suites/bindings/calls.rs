use super::{Binding, Expression, KeyStatus, SuiteOptions};
use no_mistakes_playwright::playwright_urls::computed::literal;
use oxc_ast::ast::CallExpression;
use std::path::Path;

use super::super::layers::{LayerDefinition, LayerId, LayerKey};

pub(super) fn binding(
    mut call: &CallExpression<'_>,
    keys: &KeyStatus<'_>,
    path: &Path,
) -> Option<Binding> {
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
    let mut layers = Vec::new();
    loop {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        if member.static_property_name()?.as_str()? != "extend" {
            return None;
        }
        let argument = call.arguments.first().and_then(|arg| arg.as_expression());
        let options = argument.map_or(SuiteOptions::Unknown, |value| literal(value, keys));
        layers.push(LayerDefinition {
            key: argument.map_or(LayerKey::Unknown, |value| layer_key(value, path)),
            options,
        });
        match member.object().get_inner_expression() {
            Expression::Identifier(id) => {
                layers.reverse();
                return Some(Binding::Extended(id.name.to_string(), layers));
            }
            Expression::StaticMemberExpression(root) => {
                let Expression::Identifier(namespace) = root.object.get_inner_expression() else {
                    return None;
                };
                layers.reverse();
                return Some(Binding::ExtendedMember(
                    namespace.name.to_string(),
                    root.property.name.to_string(),
                    layers,
                ));
            }
            Expression::CallExpression(inner) => call = inner,
            _ => return None,
        }
    }
}

fn layer_key(value: &Expression<'_>, path: &Path) -> LayerKey {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => {
            LayerKey::Direct(LayerId::new(path, object.span.start))
        }
        Expression::Identifier(id) => LayerKey::Local(id.name.to_string()),
        _ => LayerKey::Unknown,
    }
}
