fn record_import_meta_glob(collector: &mut ImportCollector, call: &CallExpression<'_>) {
    if !import_meta_member(&call.callee, "glob") {
        return;
    }
    let Some(first) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
        return;
    };
    let patterns = match crate::syntax_helpers::unwrap_ts_wrappers(first) {
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .map(|item| static_import_specifier(item.as_expression()?))
            .collect::<Option<Vec<_>>>(),
        other => static_import_specifier(other).map(|pattern| vec![pattern]),
    };
    let Some(patterns) = patterns else {
        // A computed exclusion can change every match, so never expand a partial array.
        collector.push_computed(
            &computed_import_specifier(first),
            ImportKind::Dynamic,
            call.span.start as usize,
        );
        return;
    };
    let eager = call.arguments.get(1).and_then(|arg| arg.as_expression()).is_some_and(|options| {
        matches!(options.get_inner_expression(), Expression::ObjectExpression(object)
            if object.properties.iter().any(|property| {
                matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop)
                    if prop.key.static_name().is_some_and(|key| key.as_str() == Some("eager"))
                        && matches!(prop.value.get_inner_expression(), Expression::BooleanLiteral(value) if value.value))
            }))
    });
    collector
        .namespace
        .facts
        .import_meta_globs
        .push((patterns, eager));
}
