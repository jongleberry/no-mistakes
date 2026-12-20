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
                let Some(matchers) =
                    glob_matchers(inputs, path, &glob.patterns, glob.base.as_deref())
                else {
                    continue;
                };
                let kind = if glob.eager {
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
                            .is_ok_and(|relative| matcher.matches(relative, glob.exhaustive))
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
fn glob_matchers(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    patterns: &[String],
    base_option: Option<&str>,
) -> Option<Vec<(std::path::PathBuf, ImportGlob, bool)>> {
    let tsconfig = inputs
        .tsconfig_catalog
        .map(|catalog| catalog.config_for(importer))
        .unwrap_or(inputs.tsconfig);
    let directory = match base_option {
        Some(base) => resolve_glob_base(inputs, importer, tsconfig, base)?,
        None => importer.parent()?.to_owned(),
    };
    let mut matchers = Vec::new();
    for pattern in patterns {
        let negative = pattern.starts_with('!');
        let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
        for (mut base, raw) in expand_glob_pattern(inputs, importer, &directory, tsconfig, pattern)? {
            let mut rest = raw.as_str();
            while let Some(parent) = rest.strip_prefix("./").unwrap_or(rest).strip_prefix("../") {
                base = base.parent()?.to_owned();
                rest = parent;
            }
            let matcher = ImportGlob::new(rest.strip_prefix("./").unwrap_or(rest))?;
            matchers.push((crate::codebase::ts_resolver::normalize_path(&base), matcher, negative));
        }
    }
    Some(matchers)
}

fn resolve_glob_base(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    tsconfig: &TsConfig,
    base: &str,
) -> Option<std::path::PathBuf> {
    let path = if let Some(relative) = base.strip_prefix('/') {
        glob_project_root(inputs, importer).join(relative)
    } else if base.starts_with("./") || base.starts_with("../") {
        importer.parent()?.join(base)
    } else {
        let (root, expanded) = expand_alias_glob(tsconfig, base)?.into_iter().next()?;
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, &expanded)
    };
    Some(crate::codebase::ts_resolver::normalize_path(&path))
}

fn expand_glob_pattern(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    directory: &Path,
    tsconfig: &TsConfig,
    pattern: &str,
) -> Option<Vec<(std::path::PathBuf, String)>> {
    if let Some(rest) = pattern.strip_prefix('/') {
        Some(vec![(glob_project_root(inputs, importer).to_owned(), rest.to_owned())])
    } else if pattern.starts_with("./") || pattern.starts_with("../") {
        Some(vec![(directory.to_owned(), pattern.to_owned())])
    } else {
        expand_alias_glob(tsconfig, pattern)
    }
}

fn expand_alias_glob(tsconfig: &TsConfig, pattern: &str) -> Option<Vec<(std::path::PathBuf, String)>> {
    let mut best: Option<(usize, Vec<String>)> = None;
    for (alias, targets) in &tsconfig.paths {
        let matched = if let Some((prefix, suffix)) = alias.split_once('*') {
            pattern
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(suffix))
                .map(|mid| (prefix.len(), targets.iter().map(|t| t.replacen('*', mid, 1)).collect()))
        } else if pattern == alias {
            Some((usize::MAX, targets.clone()))
        } else {
            None
        };
        if let Some((score, expanded)) = matched {
            if best.as_ref().is_none_or(|(prev, _)| score > *prev) {
                best = Some((score, expanded));
            }
        }
    }
    best.map(|(_, expanded)| {
        expanded
            .into_iter()
            .map(|target| (tsconfig.paths_dir.clone(), target))
            .collect()
    })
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

include!("edge_import_meta_glob_matcher.rs");
