use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression};
use crate::playwright_config::writes::MountWrites;
use oxc_span::GetSpan;

/// Resolve only the selected branch. A sibling may belong to a different deployment.
pub(super) fn selected<'a>(
    visitor: &super::Evidence<'_, 'a>,
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    with_keys(visitor, value, bindings, written, evidence, Vec::new())
}

pub(super) fn with_keys<'a>(
    visitor: &super::Evidence<'_, 'a>,
    mut value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
    mut keys: Vec<Option<String>>,
) -> Option<&'a Expression<'a>> {
    let mut seen = BTreeSet::new();
    loop {
        let inner = super::arguments::captured(value, bindings).get_inner_expression();
        if written.changed_initializer(inner.span().start, &keys) {
            *evidence = Some(inner.span().start);
            return None;
        }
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
                if let Some(start) = uncertain_binding(visitor, id, bindings, written, &keys) {
                    *evidence = Some(start);
                    return None;
                }
                if let Some(key) = keys.last() {
                    let name = id.name.as_str();
                    if super::patterns::rest_changed(name, &keys, bindings, written) {
                        *evidence = Some(id.span.start);
                        return None;
                    }
                    if let Some(source) = bindings.get(&format!("...{name}")) {
                        if key
                            .as_ref()
                            .is_some_and(|key| bindings.contains_key(&format!("!{name}[{key}]")))
                        {
                            return None;
                        }
                        value = source;
                        continue;
                    }
                    if let Some(key) = key {
                        if let Some(element) = bindings.get(&format!("{name}[{key}]")) {
                            keys.pop();
                            if keys.is_empty() {
                                return Some(element);
                            }
                            value = element;
                            continue;
                        }
                    } else {
                        let prefix = format!("{name}[");
                        *evidence = bindings
                            .range(prefix.clone()..)
                            .take_while(|(key, _)| key.starts_with(&prefix))
                            .find_map(|(_, element)| visitor.at(element, &keys[..keys.len() - 1]));
                        if evidence.is_some() {
                            return None;
                        }
                    }
                }
                let Some(binding) = bindings.get(id.name.as_str()) else {
                    *evidence = visitor.named_selection(id.name.as_str(), &keys);
                    return None;
                };
                value = binding;
            }
            Expression::ArrayExpression(array) => {
                value = element(visitor, array, &mut keys, evidence)?;
                if keys.is_empty() {
                    return Some(super::arguments::captured(value, bindings));
                }
            }
            Expression::ObjectExpression(object) => {
                let Some(key) = keys.pop()? else {
                    *evidence = visitor.possible(object, &keys);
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
                    return Some(super::arguments::captured(value, bindings));
                }
            }
            _ => {
                *evidence = visitor.alternatives(inner, &keys);
                return None;
            }
        }
    }
}

fn uncertain_binding<'a>(
    visitor: &super::Evidence<'_, 'a>,
    id: &oxc_ast::ast::IdentifierReference<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    keys: &[Option<String>],
) -> Option<u32> {
    let name = id.name.as_str();
    if bindings.contains_key(&format!("?{name}"))
        || written.contains(name)
        || written.overlaps(name, keys)
    {
        return Some(id.span.start);
    }
    let default = bindings.get(&format!("={name}"))?;
    visitor.branch(id.span.start)?.at(default, keys)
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
    keys: &mut Vec<Option<String>>,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let Some(index) = keys.pop()?.and_then(|key| key.parse::<usize>().ok()) else {
        *evidence = visitor.possible_element(array, keys);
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

/// A parameterized factory normally provides evidence only. When it
/// selects a captured caller object, its literal mount is safe to read.
pub(super) fn returned<'a>(
    visitor: &super::Evidence<'_, 'a>,
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
    shadowed: bool,
) -> Option<&'a Expression<'a>> {
    let result = selected(visitor, value, bindings, written, evidence)?;
    if shadowed
        && !bindings
            .iter()
            .any(|(key, source)| key.starts_with(':') && std::ptr::eq(*source, result))
    {
        *evidence = visitor.result(result);
        return None;
    }
    Some(result)
}
