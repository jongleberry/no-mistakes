use super::{state, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};

pub(in crate::embedded::walk) fn receiver<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
    properties: &[String],
) -> Option<Option<&'a Expression<'a>>> {
    receiver_with_property(visitor, expression, properties)
        .map(|entry| entry.map(|(_, value)| value))
}

pub(in crate::embedded::walk::transaction) fn receiver_with_property<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
    properties: &[String],
) -> Option<Option<(String, &'a Expression<'a>)>> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expression) else {
        return (!matches!(
            unwrap_ts_wrappers(expression),
            Expression::ArrayExpression(_)
        ))
        .then_some(None);
    };
    let mut selected = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Some(None);
        };
        let Some(name) = property
            .key
            .static_name()
            .filter(|_| !property.key.is_computed())
            .and_then(|name| name.as_str().map(str::to_owned))
        else {
            return Some(None);
        };
        if !properties.iter().any(|candidate| candidate == &name) {
            continue;
        }
        if selected.is_some() {
            return Some(None);
        }
        selected = Some(match value_receiver(visitor, &property.value) {
            Some(value) => Some((name, value)),
            None => return Some(None),
        });
    }
    selected
}

pub(in crate::embedded::walk::transaction) fn value_receiver<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    let value = unwrap_ts_wrappers(expression);
    match value {
        Expression::Identifier(_) => Some(value),
        Expression::StaticMemberExpression(member) if member.property.name == "query" => {
            (!state::callable(visitor, &member.object)).then(|| unwrap_ts_wrappers(&member.object))
        }
        _ => None,
    }
}
