use super::super::keys::{Part, Selector};
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use serde_yaml::Value;

pub(crate) struct SelectorValues<'a> {
    pub(crate) values: Vec<Selected<'a>>,
    pub(crate) has_missing: bool,
}

/// A value and where it is written.
#[derive(Clone)]
pub(crate) struct Selected<'a> {
    pub(crate) at: ConfigPath,
    pub(crate) value: &'a Value,
}

impl PartialEq for Selected<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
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
            .map(|selected| vec![selected.value])
            .collect();
    };
    let mut groups = Vec::new();
    for parent in walk(value, &parts[..last], true).values {
        let Some(items) = parent.value.as_sequence() else {
            groups.push(Vec::new());
            continue;
        };
        let rest = &parts[last + 1..];
        groups.push(
            items
                .iter()
                .flat_map(|item| walk(item, rest, true).values)
                .map(|selected| selected.value)
                .collect(),
        );
    }
    groups
}

fn walk<'a>(value: &'a Value, parts: &[Part<'_>], skip_missing: bool) -> SelectorValues<'a> {
    let at = ConfigPath::default();
    let mut current = vec![Some(Selected { at, value })];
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
    selected: Option<Selected<'a>>,
    part: &Part<'_>,
    skip_missing: bool,
    next: &mut Vec<Option<Selected<'a>>>,
    has_missing: &mut bool,
) {
    let child = match (part, selected) {
        (
            Part::Each,
            Some(Selected {
                at,
                value: Value::Sequence(items),
            }),
        ) => {
            next.extend(items.iter().enumerate().map(|(index, value)| {
                let at = at.clone().index(index);
                Some(Selected { at, value })
            }));
            return;
        }
        (
            Part::Index(index),
            Some(Selected {
                at,
                value: Value::Sequence(items),
            }),
        ) => {
            let at = at.index(*index);
            items.get(*index).map(|value| Selected { at, value })
        }
        (Part::Name(name), Some(Selected { at, value })) => {
            let at = at.key(*name);
            value.get(name).map(|value| Selected { at, value })
        }
        _ => None,
    };
    match child {
        Some(child) => next.push(Some(child)),
        None => push_missing(skip_missing, next, has_missing),
    }
}

fn push_missing(skip_missing: bool, next: &mut Vec<Option<Selected<'_>>>, has_missing: &mut bool) {
    if skip_missing {
        return;
    }
    *has_missing = true;
    next.push(None);
}
