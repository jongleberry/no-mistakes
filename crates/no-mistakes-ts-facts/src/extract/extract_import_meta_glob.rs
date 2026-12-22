use crate::glob_braces::expand_braces;

/// A pattern or base whose root only the project's aliases can name. The facts
/// pass has no tsconfig, so the graph decides whether the alias exists; the
/// call is recorded here so an alias that does not resolve is never silent.
fn glob_needs_alias(pattern: &str) -> bool {
    let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
    !(pattern.starts_with('/')
        || pattern.starts_with("./")
        || pattern.starts_with("../")
        || pattern.starts_with("**"))
}

/// Braces expand exactly and every alternative is valid glob syntax.
fn glob_pattern_is_readable(pattern: &str) -> bool {
    expand_braces(pattern.strip_prefix('!').unwrap_or(pattern)).is_ok_and(|alternatives| {
        alternatives.iter().all(|alternative| {
            globset::GlobBuilder::new(alternative)
                .literal_separator(true)
                .build()
                .is_ok()
        })
    })
}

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
    // exactly, or is not a glob at all, is unknown, never a partial guess.
    if let Some(pattern) = patterns
        .iter()
        .find(|pattern| !glob_pattern_is_readable(pattern))
    {
        collector.push_computed(pattern, ImportKind::Dynamic, offset);
        return;
    }
    let mut glob = ImportMetaGlob {
        patterns,
        ..Default::default()
    };
    let mut unknown = Vec::new();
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
        // A key that could be `base` leaves the other options usable but is unknown.
        if options.unreadable_key {
            unknown.push("<computed>".to_owned());
        }
        glob.eager = options.eager;
        glob.exhaustive = options.exhaustive;
        glob.base = options.base;
    }
    // Vite scans a positive pattern that starts with `**` from the filesystem
    // root, so no file of this project is provable; other patterns still apply.
    unknown.extend(
        glob.patterns
            .iter()
            .filter(|pattern| pattern.starts_with("**"))
            .cloned(),
    );
    unknown.extend(
        glob.patterns
            .iter()
            .filter(|pattern| glob_needs_alias(pattern))
            .cloned(),
    );
    unknown.extend(
        glob.base
            .iter()
            .filter(|base| glob_needs_alias(base))
            .cloned(),
    );
    for specifier in unknown {
        collector.push_computed(&specifier, ImportKind::Dynamic, offset);
    }
    collector.namespace.facts.import_meta_globs.push(glob);
}
