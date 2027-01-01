fn route_scan_files(
    root: &Path,
    opts: &crate::codebase::config::RouteOptions,
    graph_files: &GraphFiles,
) -> Vec<PathBuf> {
    if opts.scan_patterns.is_empty() {
        return graph_files
            .all()
            .iter()
            .filter(|path| path.starts_with(root) && crate::codebase::dependencies::extract::is_indexable(path))
            .cloned()
            .collect();
    }
    let mut scan_gb = globset::GlobSetBuilder::new();
    for glob in opts.scan_patterns.iter().filter_map(|g| Glob::new(g).ok()) {
        scan_gb.add(glob);
    }
    let scan_patterns = scan_gb
        .build()
        .expect("globset with individually validated scan globs should build");
    graph_files
        .all()
        .iter()
        .filter(|p| {
            p.strip_prefix(root)
                .map(|rel| scan_patterns.is_match(rel))
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

fn route_pattern_should_skip(
    route_pattern: &str,
    backend_prefixes: &[String],
    backend_exact: &[String],
    has_backend_filter: bool,
    frontend_root_empty: bool,
) -> bool {
    let is_backend = backend_prefixes
        .iter()
        .any(|prefix| route_pattern.starts_with(prefix.as_str()))
        || backend_exact.iter().any(|exact| exact == route_pattern);
    has_backend_filter && !is_backend && frontend_root_empty
}

fn route_ref_can_reach_target(
    source: &Path,
    def_file: &Path,
    frontend_root: Option<&Path>,
) -> bool {
    use crate::codebase::ts_routes::defs_frontend;
    let Some(frontend_root) = frontend_root else {
        return true;
    };
    let Ok(def_rel) = def_file.strip_prefix(frontend_root) else {
        return true;
    };
    let Some(owner_rel) = defs_frontend::intercepting_owner_dir(def_rel) else {
        return true;
    };
    let Ok(source_rel) = source.strip_prefix(frontend_root) else {
        return true;
    };
    let is_source_page = source_rel.file_stem().and_then(|s| s.to_str()) == Some("page")
        && source_rel
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext, "tsx" | "ts" | "jsx" | "js"));
    if !is_source_page {
        return true;
    }
    let owner_dir = frontend_root.join(owner_rel);
    source
        .parent()
        .is_some_and(|dir| dir.starts_with(&owner_dir))
}

#[cfg(test)]
fn push_matching_route_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    route_pattern: &str,
    all_patterns: &[String],
    pattern_to_files: &HashMap<String, Vec<PathBuf>>,
    frontend_root: Option<&Path>,
    interner: &PathInterner,
) {
    use crate::codebase::ts_routes::matcher;

    for pattern in all_patterns {
        if matcher::matches(route_pattern, pattern) {
            if let Some(def_files) = pattern_to_files.get(pattern) {
                for def_file in def_files.iter().filter(|def_file| {
                    *def_file != source
                        && route_ref_can_reach_target(source, def_file, frontend_root)
                }) {
                    push_route_ref_edge(edges, source, def_file, interner);
                }
            }
        }
    }
}

#[cfg(test)]
fn route_helper_ref_patterns(
    path: &Path,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    facts: &dyn TsFactLookup,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    graph_files: &GraphFiles,
) -> Vec<String> {
    let mut patterns: Vec<_> =
        route_helper_ref_patterns_with_lines(path, file_facts, facts, resolver, graph_files)
            .into_iter()
            .map(|(_, pattern)| pattern)
            .collect();
    patterns.sort();
    patterns.dedup();
    patterns
}

pub(crate) fn route_helper_ref_patterns_with_lines(
    path: &Path, file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    facts: &dyn TsFactLookup, resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    graph_files: &GraphFiles,
) -> Vec<(u32, String)> {
    let mut patterns: Vec<_> = resolve_route_helper_ref_entries(
        path, file_facts, facts, resolver, graph_files,
    )
    .into_iter()
    .map(|(line, pattern, _)| (line, pattern))
    .collect();
    patterns.sort();
    patterns.dedup();
    patterns
}

pub(crate) fn route_helper_ref_patterns_with_methods(
    path: &Path, file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    facts: &dyn TsFactLookup, resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    graph_files: &GraphFiles,
) -> Vec<(String, Option<String>)> {
    let mut patterns: Vec<_> = resolve_route_helper_ref_entries(
        path, file_facts, facts, resolver, graph_files,
    )
    .into_iter()
    .map(|(_, pattern, method)| (pattern, method))
    .collect();
    patterns.sort();
    patterns.dedup();
    patterns
}

fn resolve_route_helper_ref_entries(
    path: &Path, file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    facts: &dyn TsFactLookup, resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    graph_files: &GraphFiles,
) -> Vec<(u32, String, Option<String>)> {
    let inputs = RouteHelperResolutionInputs { facts, resolver, graph_files };
    let mut patterns = Vec::new();
    for helper_ref in &file_facts.route_helper_refs {
        let mut helper_patterns =
            local_route_helper_patterns(&helper_ref.callee, &file_facts.route_helpers);
        helper_patterns.extend(imported_route_helper_patterns(
            path,
            &helper_ref.callee,
            &file_facts.route_helper_imports,
            inputs,
        ));
        patterns.extend(
            route_helper_ref_wrapped_patterns(helper_ref, helper_patterns)
                .into_iter()
                .map(|pattern| (helper_ref.line, pattern, helper_ref.method.clone())),
        );
    }
    patterns
}

#[derive(Clone, Copy)]
struct RouteHelperResolutionInputs<'a> {
    facts: &'a dyn TsFactLookup,
    resolver: &'a dyn crate::codebase::ts_resolver::ImportResolution,
    graph_files: &'a GraphFiles,
}

fn local_route_helper_patterns(
    callee: &str,
    helpers: &[crate::codebase::ts_routes::refs::RouteHelper],
) -> Vec<String> {
    helpers
        .iter()
        .find(|helper| helper.name == callee)
        .map(|helper| helper.patterns.clone())
        .unwrap_or_default()
}

include!("edge_route_helper_refs_imports.rs");
