use crate::glob_braces::{expand_braces, has_extglob};

/// A pattern or base whose root only the project's aliases can name. The facts
/// pass has no tsconfig, so it keeps these as a separate fact and the graph
/// reports the ones no alias names; a resolvable one is an ordinary import.
fn glob_needs_alias(pattern: &str) -> bool {
    let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
    !(pattern.starts_with('/')
        || pattern.starts_with("./")
        || pattern.starts_with("../")
        || pattern.starts_with("**"))
}

/// Braces expand exactly, no extglob group is present, and every alternative is
/// valid glob syntax.
fn glob_pattern_is_readable(pattern: &str) -> bool {
    !has_extglob(pattern)
        && expand_braces(pattern.strip_prefix('!').unwrap_or(pattern)).is_ok_and(|alternatives| {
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
    let offset = call.span.start as usize;
    let Some(first_argument) = call.arguments.first() else {
        return;
    };
    let Some(first) = first_argument.as_expression() else {
        // `import.meta.glob(...patterns)`: the patterns are not readable.
        push_computed_glob(collector, "<computed>", offset, &[], false, None, false);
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
        push_computed_glob(collector, &computed_import_specifier(first), offset, &[], false, None, false);
        return;
    };
    // Vite expands braces before it matches, so a form that cannot be expanded
    // exactly, or is not a glob at all, is unknown, never a partial guess.
    if let Some(pattern) = patterns.iter().find(|pattern| !glob_pattern_is_readable(pattern)) {
        push_computed_glob(collector, pattern, offset, &patterns, false, None, false);
        return;
    }
    let mut glob = ImportMetaGlob {
        patterns,
        line: import_line_at(&collector.line_starts, offset),
        ..Default::default()
    };
    let mut unknown = Vec::new();
    if let Some(argument) = call.arguments.get(1) {
        let object = argument.as_expression().map(|expr| expr.get_inner_expression());
        let mut options = GlobOptions::default();
        match object {
            Some(Expression::ObjectExpression(object))
                if apply_glob_options(object, &mut options).is_some() => {}
            _ => {
                let specifier = options.unreadable_base.as_deref().unwrap_or("<computed>");
                push_computed_glob(collector, specifier, offset, &glob.patterns, false, None, false);
                return;
            }
        }
        // An option the analyzer does not model leaves the other options usable
        // but is unknown.
        if options.uncertain {
            unknown.push("<computed>".to_owned());
        }
        glob.eager = options.eager;
        glob.exhaustive = options.exhaustive;
        glob.base = options.base;
        glob.import_name = options.import_name;
        glob.asset_query = options.asset_query;
    }
    // Vite scans a positive pattern that starts with `**` from the filesystem
    // root, so no file of this project is provable; other patterns still apply.
    unknown.extend(glob.patterns.iter().filter(|pattern| pattern.starts_with("**")).cloned());
    for specifier in unknown {
        // An unmodeled option may move where a pattern is matched from,
        let rooted = specifier.starts_with("**");
        // and a computed key may be a second `import`, so it keeps no name.
        let (patterns, name) = if rooted {
            (std::slice::from_ref(&specifier), glob.import_name.as_deref())
        } else {
            (glob.patterns.as_slice(), None)
        };
        push_computed_glob(collector, &specifier, offset, patterns, rooted, name, glob.asset_query);
    }
    glob.alias_inputs = glob
        .patterns
        .iter()
        .chain(glob.base.iter())
        .filter(|input| glob_needs_alias(input))
        .cloned()
        .collect();
    collector.namespace.facts.import_meta_globs.push(glob);
}
