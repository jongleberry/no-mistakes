use crate::glob_braces::expand_braces;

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
    let offset = call.span.start as usize;
    let Some(patterns) = patterns else {
        // A computed exclusion can change every match, so never expand a partial array.
        collector.push_computed(
            &computed_import_specifier(first),
            ImportKind::Dynamic,
            offset,
        );
        return;
    };
    // Vite expands braces before it matches, so a form that cannot be expanded
    // exactly is unknown, never a partial guess.
    if let Some(pattern) = patterns
        .iter()
        .find(|pattern| expand_braces(pattern.strip_prefix('!').unwrap_or(pattern)).is_err())
    {
        collector.push_computed(pattern, ImportKind::Dynamic, offset);
        return;
    }
    let mut glob = ImportMetaGlob {
        patterns,
        ..Default::default()
    };
    if let Some(argument) = call.arguments.get(1) {
        let object = argument
            .as_expression()
            .map(|expr| expr.get_inner_expression());
        let mut options = GlobOptions::default();
        match object {
            Some(Expression::ObjectExpression(object))
                if apply_glob_options(object, &mut options).is_some() => {}
            _ => {
                collector.push_computed("<computed>", ImportKind::Dynamic, offset);
                return;
            }
        }
        glob.eager = options.eager;
        glob.exhaustive = options.exhaustive;
        glob.base = options.base;
    }
    // Vite scans a positive pattern that starts with `**` from the filesystem
    // root, so no file of this project is provable. Other patterns still apply.
    if let Some(pattern) = glob
        .patterns
        .iter()
        .find(|pattern| pattern.starts_with("**"))
    {
        collector.push_computed(pattern, ImportKind::Dynamic, offset);
    }
    collector.namespace.facts.import_meta_globs.push(glob);
}
