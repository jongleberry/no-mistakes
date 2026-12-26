use super::{bind_pattern, field_name, selected, BTreeMap, BindingPattern, Expression};

/// A rest parameter receives a new array. Its positions can themselves
/// be bound by an array pattern or by numeric object keys.
pub(in super::super) fn bind_rest<'a>(
    mut pattern: &'a BindingPattern<'a>,
    mut values: &[Option<&'a Expression<'a>>],
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    written: Option<&super::MountWrites>,
) {
    let mut excluded = std::collections::BTreeSet::new();
    loop {
        let mut bind = |index: usize, field: &'a BindingPattern<'a>| {
            let item = values.get(index).copied().flatten();
            if let Some((target, value)) = selected(field, item, bindings, written) {
                bind_pattern(target, value, bindings, written);
            }
        };
        match pattern {
            BindingPattern::ArrayPattern(array) => {
                for (index, field) in array.elements.iter().enumerate() {
                    if let Some(field) = field.as_binding_pattern() {
                        bind(index, field);
                    }
                }
                let Some(rest) = &array.rest else { return };
                pattern = &rest.argument;
                values = values.get(array.elements.len()..).unwrap_or_default();
            }
            BindingPattern::ObjectPattern(object) => {
                for field in &object.properties {
                    let Some(name) = field_name(&field.key, bindings) else {
                        if let Some(value) = values.iter().flatten().next() {
                            super::opaque(&field.value, value, bindings);
                        }
                        continue;
                    };
                    let index = name.parse::<usize>().ok().filter(|n| n.to_string() == name);
                    excluded.extend(index);
                    let item = index.and_then(|index| values.get(index).copied().flatten());
                    if let Some((target, value)) = selected(&field.value, item, bindings, written) {
                        bind_pattern(target, value, bindings, written);
                    }
                }
                let Some(rest) = &object.rest else { return };
                // Object rest copies enumerable indexes without renumbering.
                pattern = &rest.argument;
            }
            BindingPattern::BindingIdentifier(id) => {
                for (index, value) in values.iter().enumerate() {
                    if excluded.contains(&index) {
                        continue;
                    }
                    if let Some(value) = value {
                        bindings.insert(format!("{}[{index}]", id.name), value);
                    }
                }
                return;
            }
            BindingPattern::AssignmentPattern(_) => return,
        }
    }
}
