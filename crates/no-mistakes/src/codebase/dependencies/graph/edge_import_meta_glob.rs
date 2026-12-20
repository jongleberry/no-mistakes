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
    let directory = importer.parent()?;
    let directory = match base_option {
        Some(base) => {
            let path = match base.strip_prefix('/') {
                Some(relative) => glob_project_root(inputs, importer).join(relative),
                None => directory.join(base),
            };
            crate::codebase::ts_resolver::normalize_path(&path)
        }
        None => directory.to_owned(),
    };
    patterns
        .iter()
        .map(|pattern| {
            let negative = pattern.starts_with('!');
            let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
            let (mut base, mut rest) = if let Some(rest) = pattern.strip_prefix('/') {
                (glob_project_root(inputs, importer), rest)
            } else {
                (directory.as_path(), pattern)
            };
            while let Some(parent) = rest.strip_prefix("./").unwrap_or(rest).strip_prefix("../") {
                base = base.parent()?;
                rest = parent;
            }
            let matcher = ImportGlob::new(rest.strip_prefix("./").unwrap_or(rest))?;
            Some((base.to_owned(), matcher, negative))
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

struct ImportGlob {
    full: globset::GlobMatcher,
    segments: Vec<globset::GlobMatcher>,
}

impl ImportGlob {
    fn new(pattern: &str) -> Option<Self> {
        let full = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .ok()?
            .compile_matcher();
        let segments = pattern
            .split('/')
            .map(|part| globset::Glob::new(part).map(|glob| glob.compile_matcher()))
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        Some(Self { full, segments })
    }

    fn matches(&self, relative: &Path, exhaustive: bool) -> bool {
        self.full.is_match(relative)
            && (exhaustive
                || !relative
                    .iter()
                    .any(|part| part.as_encoded_bytes().starts_with(b"."))
                || self.matches_hidden(relative))
    }

    // Track reachable path prefixes so ** can consume zero or more visible
    // components without shifting the dot check onto the wrong segment.
    fn matches_hidden(&self, relative: &Path) -> bool {
        let parts: Vec<_> = relative.iter().collect();
        let mut reachable = vec![false; parts.len() + 1];
        reachable[0] = true;
        for segment in &self.segments {
            let pattern = segment.glob().glob();
            if pattern == "**" {
                for (i, part) in parts.iter().enumerate() {
                    reachable[i + 1] |= reachable[i] && !part.as_encoded_bytes().starts_with(b".");
                }
            } else {
                for (i, part) in parts.iter().enumerate().rev() {
                    reachable[i + 1] = reachable[i]
                        && (pattern.starts_with('.') || !part.as_encoded_bytes().starts_with(b"."))
                        && segment.is_match(part);
                }
                reachable[0] = false;
            }
        }
        reachable[parts.len()]
    }
}
