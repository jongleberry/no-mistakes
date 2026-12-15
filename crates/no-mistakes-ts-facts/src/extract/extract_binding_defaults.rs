fn binding_defaults(
    collector: &ImportCollector,
    pattern: &BindingPattern<'_>,
    slot: usize,
    fallback: Option<&Expression<'_>>,
    path: &mut Vec<(String, Option<extract_value_flow::ValueExpression>)>,
    ranges: &mut Vec<extract_value_flow::DefaultRange>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(_) => {}
        BindingPattern::AssignmentPattern(default) => {
            binding_defaults(
                collector,
                &default.left,
                slot,
                Some(&default.right),
                path,
                ranges,
            );
            let span = default.right.span();
            ranges.push(extract_value_flow::DefaultRange {
                span: span.start..span.end,
                slot,
                path: path.clone(),
            });
        }
        BindingPattern::ObjectPattern(object) => {
            let fallback = fallback.map(|expr| collector.value_expression(expr));
            for property in &object.properties {
                if property.key.is_computed() {
                    continue;
                }
                if let Some(key) = crate::syntax_helpers::static_property_key_name(&property.key) {
                    path.push((key.into_owned(), fallback.clone()));
                    binding_defaults(collector, &property.value, slot, None, path, ranges);
                    path.pop();
                }
            }
        }
        BindingPattern::ArrayPattern(array) => {
            let fallback = fallback.map(|expr| collector.value_expression(expr));
            for (index, element) in array.elements.iter().enumerate() {
                if let Some(element) = element.as_binding_pattern() {
                    path.push((index.to_string(), fallback.clone()));
                    binding_defaults(collector, element, slot, None, path, ranges);
                    path.pop();
                }
            }
        }
    }
}
