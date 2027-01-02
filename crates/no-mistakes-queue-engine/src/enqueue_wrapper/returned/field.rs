use super::{body, referenced_symbol, value, Field, QueueVisitor};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{BindingPattern, Expression};

pub(super) fn field<'a>(
    v: &QueueVisitor<'a>,
    param: &'a BindingPattern<'a>,
    expr: &'a Expression<'a>,
) -> Option<Field> {
    let scope = v.scoping?;
    match (param, expr.get_inner_expression()) {
        (BindingPattern::ObjectPattern(pattern), Expression::Identifier(id)) => {
            let symbol = referenced_symbol(v, id)?;
            for prop in &pattern.properties {
                let Some(binding) = prop.value.get_binding_identifier() else {
                    continue;
                };
                if binding.symbol_id.get() != Some(symbol)
                    || prop.key.is_computed()
                    || !body::stable(scope, binding)
                {
                    continue;
                }
                let fallback = match &prop.value {
                    BindingPattern::AssignmentPattern(a) => Some(value(v, &a.right)),
                    _ => None,
                };
                return Some(Field {
                    key: property_key_name(&prop.key)?.to_string(),
                    fallback,
                });
            }
            None
        }
        (
            BindingPattern::BindingIdentifier(binding),
            Expression::StaticMemberExpression(member),
        ) => {
            let Expression::Identifier(id) = member.object.get_inner_expression() else {
                return None;
            };
            (binding.symbol_id.get() == Some(referenced_symbol(v, id)?)
                && body::stable(scope, binding))
            .then(|| Field {
                key: member.property.name.to_string(),
                fallback: None,
            })
        }
        _ => None,
    }
}
