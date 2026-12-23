use super::super::keys::{Part, Selector};
use serde_yaml::Value;

pub(crate) struct SelectorValues<'a> {
    pub(crate) values: Vec<&'a Value>,
    pub(crate) has_missing: bool,
}

pub(crate) fn values_at_selector<'a>(
    value: &'a Value,
    selector: Selector<'_>,
) -> SelectorValues<'a> {
    walk(value, &selector.parts(), false)
}

pub(crate) fn any_groups<'a>(value: &'a Value, selector: Selector<'_>) -> Vec<Vec<&'a Value>> {
    let parts = selector.parts();
    let Some(last) = parts.iter().rposition(|part| matches!(part, Part::Each)) else {
        return walk(value, &parts, true)
            .values
            .into_iter()
            .map(|selected| vec![selected])
            .collect();
    };
    let mut groups = Vec::new();
    for parent in walk(value, &parts[..last], true).values {
        let Some(items) = parent.as_sequence() else {
            groups.push(Vec::new());
            continue;
        };
        let rest = &parts[last + 1..];
        groups.push(
            items
                .iter()
                .flat_map(|item| walk(item, rest, true).values)
                .collect(),
        );
    }
    groups
}

fn walk<'a>(value: &'a Value, parts: &[Part<'_>], skip_missing: bool) -> SelectorValues<'a> {
    let mut current = vec![Some(value)];
    let mut has_missing = false;
    for part in parts {
        let mut next = Vec::new();
        for selected in current {
            step_part(selected, part, skip_missing, &mut next, &mut has_missing);
        }
        current = next;
    }
    SelectorValues {
        values: current.into_iter().flatten().collect(),
        has_missing,
    }
}

fn step_part<'a>(
    selected: Option<&'a Value>,
    part: &Part<'_>,
    skip_missing: bool,
    next: &mut Vec<Option<&'a Value>>,
    has_missing: &mut bool,
) {
    let child = match part {
        Part::Each => {
            if let Some(Value::Sequence(items)) = selected {
                next.extend(items.iter().map(Some));
                return;
            }
            None
        }
        Part::Index(index) => match selected {
            Some(Value::Sequence(items)) => items.get(*index),
            _ => None,
        },
        Part::Name(name) => selected.and_then(|selected| selected.get(name)),
    };
    match child {
        Some(child) => next.push(Some(child)),
        None => push_missing(skip_missing, next, has_missing),
    }
}

fn push_missing(skip_missing: bool, next: &mut Vec<Option<&Value>>, has_missing: &mut bool) {
    if skip_missing {
        return;
    }
    *has_missing = true;
    next.push(None);
}
