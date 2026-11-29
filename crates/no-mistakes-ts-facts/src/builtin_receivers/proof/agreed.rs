use super::ValueKind;

pub(super) fn agreed(values: &[Option<ValueKind>]) -> Option<ValueKind> {
    let first = values.first().copied().flatten()?;
    if values.iter().all(|value| *value == Some(first)) {
        return Some(first);
    }
    let ValueKind::Array {
        element,
        empty,
        length,
    } = first
    else {
        return None;
    };
    values
        .iter()
        .all(|value| matches!(value, Some(ValueKind::Array { .. })))
        .then(|| ValueKind::Array {
            element: values
                .iter()
                .all(|value| {
                    matches!(value,
                Some(ValueKind::Array { element: other, empty: other_empty, length: other_len })
                    if *other == element && *other_empty == empty
                        && (*other_len == Some(0)) == (length == Some(0)))
                })
                .then_some(element)
                .flatten(),
            empty: values
                .iter()
                .all(|value| matches!(value, Some(ValueKind::Array { empty: true, .. }))),
            length: match values.first().copied().flatten() {
                Some(ValueKind::Array {
                    length: Some(len), ..
                }) if values.iter().all(|value| {
                    matches!(value,
                        Some(ValueKind::Array { length: Some(other), .. }) if *other == len)
                }) =>
                {
                    Some(len)
                }
                _ => None,
            },
        })
}
