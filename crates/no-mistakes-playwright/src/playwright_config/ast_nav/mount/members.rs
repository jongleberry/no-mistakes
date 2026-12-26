use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression};
use crate::playwright_config::writes::MountWrites;
use oxc_span::GetSpan;

/// Resolve only the selected branch. A sibling may belong to a different deployment.
pub(super) fn selected<'a>(
    visitor: &super::Evidence<'_, 'a>,
    mut value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        if let Some(start) = super::commonjs::module_load(inner) {
            *evidence = Some(start);
            return None;
        }
        if !seen.insert((inner.span().start, inner.span().end)) {
            return None;
        }
        if let Some(member) = inner.as_member_expression() {
            keys.push(member_key(inner));
            value = member.object();
            continue;
        }
        match inner {
            Expression::AwaitExpression(wait) => value = &wait.argument,
            Expression::Identifier(id) => {
                if written.contains(id.name.as_str()) || written.overlaps(id.name.as_str(), &keys) {
                    *evidence = Some(id.span.start);
                    return None;
                }
                value = bindings.get(id.name.as_str())?;
            }
            Expression::ArrayExpression(array) => {
                value = element(visitor, array, keys.pop()?, evidence)?;
                if keys.is_empty() {
                    return Some(value);
                }
            }
            Expression::ObjectExpression(object) => {
                let Some(key) = keys.pop()? else {
                    *evidence = visitor.possible(object);
                    return None;
                };
                value = match lookup(object, bindings, &key) {
                    Property::Value(property, _) => &property.value,
                    Property::Absent => return None,
                    Property::Unknown(span) | Property::Accessor(span) => {
                        *evidence = Some(span.start);
                        return None;
                    }
                };
                if keys.is_empty() {
                    return Some(value);
                }
            }
            _ => return None,
        }
    }
}

fn member_key(value: &Expression<'_>) -> Option<String> {
    if let Expression::ComputedMemberExpression(index) = value {
        if let Expression::NumericLiteral(number) = index.expression.get_inner_expression() {
            return Some(number.value.to_string());
        }
    }
    value
        .as_member_expression()?
        .static_property_name()?
        .as_str()
        .map(str::to_owned)
}

fn element<'a>(
    visitor: &super::Evidence<'_, 'a>,
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    key: Option<String>,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let Some(index) = key.and_then(|key| key.parse::<usize>().ok()) else {
        *evidence = visitor.possible_element(array);
        return None;
    };
    if array
        .elements
        .iter()
        .take(index.saturating_add(1))
        .any(|item| matches!(item, oxc_ast::ast::ArrayExpressionElement::SpreadElement(_)))
    {
        *evidence = Some(array.span.start);
        return None;
    }
    array.elements.get(index)?.as_expression()
}
