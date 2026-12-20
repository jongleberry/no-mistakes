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
    let mut glob = ImportMetaGlob {
        patterns,
        ..Default::default()
    };
    if let Some(Expression::ObjectExpression(options)) = call
        .arguments
        .get(1)
        .and_then(|arg| arg.as_expression())
        .map(|expr| expr.get_inner_expression())
    {
        for property in &options.properties {
            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop) = property else {
                continue;
            };
            let value = prop.value.get_inner_expression();
            let enabled = matches!(value, Expression::BooleanLiteral(flag) if flag.value);
            match prop.key.static_name().as_ref().and_then(|key| key.as_str()) {
                Some("eager") => glob.eager = enabled,
                Some("exhaustive") => glob.exhaustive = enabled,
                Some("base") => {
                    let Some(base) = static_import_specifier(value) else {
                        collector.push_computed(
                            &computed_import_specifier(value),
                            ImportKind::Dynamic,
                            call.span.start as usize,
                        );
                        return;
                    };
                    glob.base = Some(base);
                }
                _ => {}
            }
        }
    }
    collector.namespace.facts.import_meta_globs.push(glob);
}
