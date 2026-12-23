use super::keys::{has_empty_segment, listed_value, literal_value, Part, Selector};
use super::{value_at_key, AssertionKind, PolicyWhen, ValueAssertion};
use no_mistakes_workflow_topology::structured_value::PartialYaml;
use serde_yaml::Value;

pub(super) fn key<'a>(
    value: &'a Value,
    path: &str,
    partial: Option<&PartialYaml>,
) -> Option<Option<&'a Value>> {
    let Some(partial) = partial else {
        return Some(value_at_key(value, path));
    };
    key_segments(value, path.split('.'), partial)
}

/// `listed_value` for a partially known document. `None` means unknown.
pub(super) fn listed<'a>(
    value: &'a Value,
    name: &str,
    partial: Option<&PartialYaml>,
) -> Option<Option<&'a Value>> {
    let Some(partial) = partial else {
        return Some(listed_value(value, name));
    };
    let dotted = key(value, name, Some(partial));
    if !has_empty_segment(name) || matches!(dotted, Some(Some(_))) {
        return dotted;
    }
    match child(partial, value, name) {
        Some(Some(found)) => Some(Some(found)),
        literal => dotted.and(literal),
    }
}

/// A literal key list in a partially known document. `None` means unknown.
pub(super) fn literal<'a>(
    value: &'a Value,
    keys: &[String],
    partial: Option<&PartialYaml>,
) -> Option<Option<&'a Value>> {
    let Some(partial) = partial else {
        return Some(literal_value(value, keys));
    };
    key_segments(value, keys.iter().map(String::as_str), partial)
}

fn key_segments<'a, 'b>(
    mut value: &'a Value,
    parts: impl Iterator<Item = &'b str>,
    partial: &PartialYaml,
) -> Option<Option<&'a Value>> {
    for part in parts {
        match child(partial, value, part)? {
            Some(selected) => value = selected,
            None => return Some(None),
        }
    }
    Some(Some(value))
}

pub(super) fn conditions_known(partial: &PartialYaml, conditions: &[PolicyWhen]) -> bool {
    conditions
        .iter()
        .all(|condition| condition_known(partial, condition))
}

fn condition_known(partial: &PartialYaml, condition: &PolicyWhen) -> bool {
    if !condition.key_path.is_empty() {
        key_segments(
            partial.value(),
            condition.key_path.iter().map(String::as_str),
            partial,
        )
        .is_some()
    } else if !condition.key.is_empty() {
        key(partial.value(), &condition.key, Some(partial)).is_some()
    } else {
        true
    }
}

fn child<'a>(partial: &PartialYaml, value: &'a Value, name: &str) -> Option<Option<&'a Value>> {
    let selected = value.get(name);
    if selected.is_none() && partial.mapping_unknown(value) {
        return None;
    }
    Some(selected)
}

pub(super) fn assertion_known(partial: &PartialYaml, assertion: &ValueAssertion) -> bool {
    if assertion.kind == Some(AssertionKind::AncestorOverrideSubset) {
        return super::ancestor_override_subset::inputs_known(partial, assertion);
    }
    let shape_only = matches!(
        assertion.kind,
        Some(
            AssertionKind::Boolean
                | AssertionKind::PositiveNumber
                | AssertionKind::StringArray
                | AssertionKind::StringPrefix
                | AssertionKind::StringGlob
                | AssertionKind::NotSingleFile
        )
    );
    assertion
        .selector()
        .is_none_or(|selector| walk_selector(partial, selector, shape_only))
}

pub(super) fn selector_known(partial: &PartialYaml, selector: Selector<'_>) -> bool {
    walk_selector(partial, selector, false)
}

fn walk_selector(partial: &PartialYaml, selector: Selector<'_>, shape_only: bool) -> bool {
    walk_known(partial, partial.value(), &selector.parts(), shape_only)
}

fn walk_known(partial: &PartialYaml, value: &Value, path: &[Part<'_>], shape_only: bool) -> bool {
    let Some((part, rest)) = path.split_first() else {
        return shape_only || !partial.contains_unknown(value);
    };
    let known = |item| walk_known(partial, item, rest, shape_only);
    match part {
        Part::Each => value
            .as_sequence()
            .is_none_or(|items| items.iter().all(known)),
        Part::Index(index) => value
            .as_sequence()
            .and_then(|items| items.get(*index))
            .is_none_or(known),
        Part::Name(name) => child(partial, value, name).is_some_and(|item| item.is_none_or(known)),
    }
}

#[cfg(test)]
mod tests;
