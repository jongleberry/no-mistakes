/// The resolve inputs a glob match needs, shared by the edge builder, the
/// reverse symbol index and the reverse query diagnostics.
pub(crate) struct GlobMatchInputs<'a> {
    pub(crate) root: &'a Path,
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) graph_files: &'a GraphFiles,
}

impl<'a> GlobMatchInputs<'a> {
    pub(crate) fn new(
        root: &'a Path,
        tsconfig: &'a TsConfig,
        tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
    ) -> Self {
        Self {
            root,
            tsconfig,
            tsconfig_catalog,
            graph_files,
        }
    }
}

impl<'a> From<&GraphEdgeBuildInputs<'a>> for GlobMatchInputs<'a> {
    fn from(inputs: &GraphEdgeBuildInputs<'a>) -> Self {
        Self::new(
            inputs.root,
            inputs.tsconfig,
            inputs.tsconfig_catalog,
            inputs.graph_files,
        )
    }
}

fn append_glob_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    imports: &ParsedImports<'_>,
    pass: &mut ImportPass,
) {
    let glob_inputs = &GlobMatchInputs::from(inputs);
    let per_file = imports
        .par_iter()
        .map(|(path, facts, _)| {
            let mut edges = Vec::new();
            let mut unresolved = Vec::new();
            let mut seen_unresolved = crate::fx::fx_set();
            for glob in &facts.namespaces.import_meta_globs {
                for (input, line) in unresolved_alias_inputs(glob_inputs, path, glob) {
                    if seen_unresolved.insert((line, input.clone())) {
                        unresolved.push((input, line));
                    }
                }
                let Some(rules) = glob_rules(glob_inputs, path, &glob.patterns, glob.base.as_deref())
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
            (path.to_path_buf(), edges, unresolved)
        })
        .collect::<Vec<_>>();
    for (path, edges, unresolved) in per_file {
        pass.edges.extend(edges);
        if !unresolved.is_empty() {
            pass.targets
                .entry(path)
                .or_default()
                .unresolved_glob_aliases
                .extend(unresolved);
        }
    }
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

/// Judges each pattern alone: a positive pattern with no known root is left out
/// — extraction records only a positive `**` pattern as computed, while an
/// alias input no `paths` entry names is kept as an unresolved glob fact — but
/// an exclusion that cannot be resolved, or an unresolvable `base` option,
/// drops the whole call because it may exclude any match. Braces expand after
/// the root is chosen, as in Vite, so every alternative gets its own `/` split
/// and its own leading-dot check.
// Keep directory names (including Next.js bracket segments) out of the glob grammar.
fn glob_rules(
    inputs: &GlobMatchInputs<'_>,
    importer: &Path,
    patterns: &[String],
    base_option: Option<&str>,
) -> Option<Vec<GlobRule>> {
    let tsconfig = glob_tsconfig(inputs, importer);
    let directory = match base_option {
        Some(base) => resolve_glob_base(inputs, importer, tsconfig, base)?,
        None => importer.parent()?.to_owned(),
    };
    let mut rooted = Vec::new();
    let mut bare_negative = Vec::new();
    for pattern in patterns {
        let negative = pattern.starts_with('!');
        let pattern = pattern.strip_prefix('!').unwrap_or(pattern);
        if pattern.starts_with("**") {
            // Vite never roots these at the importer, project or alias. A
            // positive one is computed at extraction and has no edges here.
            if negative {
                bare_negative.push(pattern);
            }
            continue;
        }
        let expanded = expand_glob_pattern(inputs, importer, &directory, tsconfig, pattern);
        let roots: Vec<_> = expanded
            .into_iter()
            .flatten()
            .filter_map(|(base, raw)| split_glob_directory(&base, &raw))
            .collect();
        if roots.is_empty() && negative {
            return None;
        }
        rooted.extend(roots.into_iter().map(|(base, rest)| (negative, base, rest)));
    }
    // Vite roots a negative `**` at the common directory of the positive
    // patterns; a positive `**` has no root here, so it does not move it.
    let scan_bases: Vec<_> = rooted
        .iter()
        .filter(|(negative, ..)| !negative)
        .map(|(_, base, rest)| scan_base(base, rest))
        .collect();
    let common = common_ancestor(&scan_bases)
        .unwrap_or_else(|| glob_project_root(inputs, importer).to_owned());
    let mut rules = Vec::new();
    let bare = bare_negative
        .into_iter()
        .map(|rest| (true, common.clone(), rest.to_owned()));
    for (negative, base, rest) in rooted.into_iter().chain(bare) {
        let matchers: Option<Vec<_>> = expand_braces(&rest).ok().and_then(|alternatives| {
            alternatives
                .iter()
                .map(|alt| ImportGlob::new(alt))
                .collect()
        });
        match matchers {
            Some(matchers) => rules.extend(matchers.into_iter().map(|matcher| GlobRule {
                base: base.clone(),
                matcher,
                negative,
            })),
            None if negative => return None,
            None => {}
        }
    }
    Some(rules)
}

include!("edge_import_meta_glob_base.rs");
include!("edge_import_meta_glob_matcher.rs");

#[cfg(test)]
#[path = "edge_import_meta_glob_tests.rs"]
mod edge_import_meta_glob_tests;
