fn append_glob_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    imports: &ParsedImports<'_>,
    pass: &mut ImportPass,
) {
    let edges = imports
        .par_iter()
        .flat_map_iter(|(path, facts, _)| {
            let mut edges = Vec::new();
            for glob in &facts.namespaces.import_meta_globs {
                let Some(rules) = glob_rules(inputs, path, &glob.patterns, glob.base.as_deref())
                else {
                    continue;
                };
                let kind = if glob.eager {
                    EdgeKind::Import
                } else {
                    EdgeKind::ConditionalDynamicImport
                };
                for target in inputs.graph_files.iter_visible() {
                    if target != *path && glob_includes(&rules, target, glob.exhaustive) {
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

/// One alternative of one pattern, rooted where Vite roots it.
struct GlobRule {
    base: std::path::PathBuf,
    matcher: ImportGlob,
    negative: bool,
}

fn glob_includes(rules: &[GlobRule], target: &Path, exhaustive: bool) -> bool {
    let mut included = false;
    for rule in rules {
        // Vite's ignore list skips dot files exactly as its positive patterns do.
        if target
            .strip_prefix(&rule.base)
            .is_ok_and(|relative| rule.matcher.matches(relative, exhaustive))
        {
            if rule.negative {
                return false;
            }
            included = true;
        }
    }
    included
}

/// Judges each pattern alone: a pattern with no known root is left out, never
/// the whole call. Braces expand after the root is chosen, as in Vite, so
/// every alternative gets its own `/` split and its own leading-dot check.
// Keep directory names (including Next.js bracket segments) out of the glob grammar.
fn glob_rules(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    patterns: &[String],
    base_option: Option<&str>,
) -> Option<Vec<GlobRule>> {
    let tsconfig = inputs
        .tsconfig_catalog
        .map(|catalog| catalog.config_for(importer))
        .unwrap_or(inputs.tsconfig);
    let directory = match base_option {
        Some(base) => resolve_glob_base(inputs, importer, tsconfig, base)?,
        None => importer.parent()?.to_owned(),
    };
    let mut rooted = Vec::new();
    let mut bare_negative = Vec::new();
    let mut bare_positive = false;
    for pattern in patterns {
        let negative = pattern.starts_with('!');
        let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
        if pattern.starts_with("**") {
            // Vite never roots these at the importer, project or alias.
            if negative {
                bare_negative.push(pattern);
            }
            bare_positive |= !negative;
            continue;
        }
        let expanded = expand_glob_pattern(inputs, importer, &directory, tsconfig, pattern);
        for (base, raw) in expanded.into_iter().flatten() {
            if let Some((base, rest)) = split_parent_segments(base, &raw) {
                rooted.push((negative, base, rest));
            }
        }
    }
    let scan_bases: Vec<_> = rooted
        .iter()
        .filter(|(negative, ..)| !negative)
        .map(|(_, base, rest)| scan_base(base, rest))
        .collect();
    let common = if bare_positive {
        std::path::PathBuf::from("/")
    } else {
        common_ancestor(&scan_bases)
            .unwrap_or_else(|| glob_project_root(inputs, importer).to_owned())
    };
    let mut rules = Vec::new();
    let bare = bare_negative
        .into_iter()
        .map(|rest| (true, common.clone(), rest.to_owned()));
    for (negative, base, rest) in rooted.into_iter().chain(bare) {
        let Ok(alternatives) = expand_braces(&rest) else {
            continue;
        };
        for alternative in alternatives {
            if let Some(matcher) = ImportGlob::new(&alternative) {
                rules.push(GlobRule {
                    base: base.clone(),
                    matcher,
                    negative,
                });
            }
        }
    }
    Some(rules)
}

include!("edge_import_meta_glob_base.rs");
include!("edge_import_meta_glob_matcher.rs");

#[cfg(test)]
#[path = "edge_import_meta_glob_tests.rs"]
mod edge_import_meta_glob_tests;
