use super::{bind_pattern, field_name, selected, BTreeMap, BindingPattern, Expression};

/// A rest parameter receives a new array. Its positions can themselves
/// be bound by an array pattern or by numeric object keys.
pub(in super::super) fn bind_rest<'a>(
    mut pattern: &'a BindingPattern<'a>,
    mut values: &[Option<&'a Expression<'a>>],
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    loop {
        let mut bind = |index: usize, field: &'a BindingPattern<'a>| {
            let item = values.get(index).copied().flatten();
            if let Some((target, value)) = selected(field, item, bindings) {
                bind_pattern(target, value, bindings, true);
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
                    let index = field_name(&field.key, bindings)
                        .and_then(|name| name.parse::<usize>().ok());
                    let item = index.and_then(|index| values.get(index).copied().flatten());
                    if let Some((target, value)) = selected(&field.value, item, bindings) {
                        bind_pattern(target, value, bindings, true);
                    }
                }
                return;
            }
            BindingPattern::BindingIdentifier(id) => {
                for (index, value) in values.iter().enumerate() {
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
