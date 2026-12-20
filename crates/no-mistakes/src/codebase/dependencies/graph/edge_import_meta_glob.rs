fn append_glob_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    imports: &ParsedImports<'_>,
    pass: &mut ImportPass,
) {
    let edges = imports
        .par_iter()
        .flat_map_iter(|(path, facts, _)| {
            let mut edges = Vec::new();
            for (patterns, eager) in &facts.namespaces.import_meta_globs {
                let Some(matchers) = glob_matchers(inputs, path, patterns) else {
                    continue;
                };
                let kind = if *eager {
                    EdgeKind::Import
                } else {
                    EdgeKind::ConditionalDynamicImport
                };
                for target in inputs.graph_files.iter_visible() {
                    if target == *path {
                        continue;
                    }
                    let mut included = false;
                    for (base, matcher, negative) in &matchers {
                        if target
                            .strip_prefix(base)
                            .is_ok_and(|relative| matcher.is_match(relative))
                        {
                            included = !negative;
                            if *negative {
                                break;
                            }
                        }
                    }
                    if included {
                        edges.push((
                            NodeId::file_in(&inputs.interner, *path),
                            NodeId::file_in(&inputs.interner, target),
                            kind,
                        ));
                    }
                }
            }
            edges
        })
        .collect::<Vec<_>>();
    pass.edges.extend(edges);
}

// Keep directory names (including Next.js bracket segments) out of the glob grammar.
fn glob_matchers<'a>(
    inputs: &'a GraphEdgeBuildInputs<'_>,
    importer: &'a Path,
    patterns: &[String],
) -> Option<Vec<(&'a Path, globset::GlobMatcher, bool)>> {
    patterns
        .iter()
        .map(|pattern| {
            let negative = pattern.starts_with('!');
            let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
            let (mut base, mut rest) = if let Some(rest) = pattern.strip_prefix('/') {
                (glob_project_root(inputs, importer), rest)
            } else {
                (importer.parent()?, pattern)
            };
            while let Some(parent) = rest.strip_prefix("./").unwrap_or(rest).strip_prefix("../") {
                base = base.parent()?;
                rest = parent;
            }
            let matcher = globset::GlobBuilder::new(rest.strip_prefix("./").unwrap_or(rest))
                .literal_separator(true)
                .build()
                .ok()?
                .compile_matcher();
            Some((base, matcher, negative))
        })
        .collect()
}

// Runner configs can be visible without being parsed as graph sources.
fn glob_project_root<'a>(inputs: &'a GraphEdgeBuildInputs<'_>, importer: &'a Path) -> &'a Path {
    importer
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(inputs.root) && *dir != inputs.root)
        .find(|dir| {
            ["vite.config", "vitest.config"].iter().any(|stem| {
                ["ts", "js", "mts", "mjs", "cts", "cjs"].iter().any(|ext| {
                    inputs
                        .graph_files
                        .contains_visible(&dir.join(format!("{stem}.{ext}")))
                })
            })
        })
        .unwrap_or(inputs.root)
}
