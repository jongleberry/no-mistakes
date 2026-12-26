//! Whether a destructuring pattern or its initializer writes anything.

/// Whether anything the pattern evaluates writes: a default or computed key
/// at any depth, since nested patterns evaluate in pattern order interleaved
/// with the reads exactly as the top level does.
pub(super) fn pattern_writey(pattern: &oxc_ast::ast::ObjectPattern<'_>) -> bool {
    let scan = crate::embedded::walk::variants::switch::labels::contains_write;
    pattern.properties.iter().any(|property| {
        // A computed key evaluates in pattern order too, before the
        // properties after it read, exactly as a default does.
        property.key.as_expression().is_some_and(|key| scan(key)) || binding_writey(&property.value)
    })
}

fn binding_writey(pattern: &oxc_ast::ast::BindingPattern<'_>) -> bool {
    use oxc_ast::ast::BindingPattern as Pattern;
    let scan = crate::embedded::walk::variants::switch::labels::contains_write;
    match pattern {
        Pattern::AssignmentPattern(default) => {
            scan(&default.right) || binding_writey(&default.left)
        }
        Pattern::ObjectPattern(object) => pattern_writey(object),
        Pattern::ArrayPattern(array) => {
            array
                .elements
                .iter()
                .any(|element| match element.as_binding_pattern() {
                    Some(binding) => binding_writey(binding),
                    None => false,
                })
        }
        Pattern::BindingIdentifier(_) => false,
    }
}
