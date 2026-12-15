fn binding_defaults(
    pattern: &BindingPattern<'_>,
    slot: usize,
    path: &mut Vec<String>,
    ranges: &mut Vec<extract_value_flow::DefaultRange>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(_) => {}
        BindingPattern::AssignmentPattern(default) => {
            binding_defaults(&default.left, slot, path, ranges);
            let span = default.right.span();
            ranges.push(extract_value_flow::DefaultRange {
                span: span.start..span.end,
                slot,
                path: path.clone(),
            });
        }
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                if property.key.is_computed() {
                    continue;
                }
                if let Some(key) = crate::syntax_helpers::static_property_key_name(&property.key) {
                    path.push(key.into_owned());
                    binding_defaults(&property.value, slot, path, ranges);
                    path.pop();
                }
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for (index, element) in array.elements.iter().enumerate() {
                if let Some(element) = element.as_binding_pattern() {
                    path.push(index.to_string());
                    binding_defaults(element, slot, path, ranges);
                    path.pop();
                }
            }
        }
    }
}
