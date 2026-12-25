const TEMPLATE_PROBE: &str = "__no_mistakes_template_probe__";

fn template_prefix_from_specifier(specifier: &str) -> Option<&str> {
    let (prefix, _) = specifier.split_once("${}")?;
    (!prefix.is_empty() && !prefix.starts_with("./") && !prefix.starts_with("../"))
        .then_some(prefix)
}

pub(crate) fn normalized_slash_path(path: &Path) -> String {
    no_mistakes_invocation::platform::path::os_path_to_slash_string(
        &crate::codebase::ts_resolver::normalize_path(path),
    )
}

fn strip_template_probe(path: &Path) -> Option<String> {
    let slash = normalized_slash_path(path);
    let (prefix, _) = slash.split_once(TEMPLATE_PROBE)?;
    (!prefix.is_empty()).then(|| prefix.to_owned())
}

fn classify_template_prefix(
    importer: &Path,
    prefix: &str,
    kind: ImportKind,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
) -> TemplatePrefixTarget {
    let probe = format!("{prefix}{TEMPLATE_PROBE}");
    let load = WorkspaceLoadKind::from(kind);
    let conditions = resolver.custom_conditions(importer);
    let mut prefixes = Vec::new();
    let exact_paths: Vec<String> = resolver
        .mapped_prefix_paths(prefix, importer)
        .into_iter()
        .map(|path| normalized_slash_path(&path))
        .collect();
    let is_paths_alias = resolver.matches_paths_alias(&probe, importer) || !exact_paths.is_empty();
    let mapped = resolver
        .mapped_paths(&probe, importer)
        .into_iter()
        .filter_map(|path| strip_template_probe(&path));
    if is_paths_alias {
        prefixes.extend(mapped);
    } else {
        prefixes.extend(mapped.filter(|mapped| {
            graph_files.indexable().iter().any(|file| {
                file != importer && normalized_slash_path(file).starts_with(mapped.as_str())
            })
        }));
    }
    prefixes.extend(exact_paths);
    let package_dir = if !workspace.imports_external_package(&probe, importer, load) {
        workspace
            .package_for_specifier(&probe, importer)
            .map(|pkg| {
                prefixes.extend(
                    workspace
                        .named_paths(&probe, importer, conditions)
                        .into_iter()
                        .filter_map(|path| strip_template_probe(&path)),
                );
                prefixes.extend(
                    workspace
                        .named_prefix_paths(prefix, importer, load, conditions)
                        .into_iter()
                        .map(|path| normalized_slash_path(&path)),
                );
                crate::codebase::ts_resolver::normalize_path(&pkg.dir)
            })
    } else {
        None
    };
    if is_paths_alias || package_dir.is_some() || !prefixes.is_empty() {
        prefixes.sort();
        prefixes.dedup();
        let has_visible_match = prefixes.iter().any(|mapped| {
            graph_files.iter_visible().any(|file| {
                file != importer && normalized_slash_path(file).starts_with(mapped.as_str())
            })
        });
        let fallback_if_empty = !has_visible_match
            && (is_paths_alias || package_dir.is_some())
            && workspace.specifier_is_undeclared(&probe, importer, load);
        return TemplatePrefixTarget::Prefixes {
            prefixes,
            package_dir,
            fallback_if_empty,
        };
    }
    let matching_ws = workspace.workspace_packages_with_prefix(prefix);
    if !matching_ws.is_empty() {
        prefixes = matching_ws
            .into_iter()
            .map(|pkg| {
                let mut dir = normalized_slash_path(&pkg.dir);
                if !dir.ends_with('/') {
                    dir.push('/');
                }
                dir
            })
            .collect();
        prefixes.sort();
        prefixes.dedup();
        return TemplatePrefixTarget::Prefixes {
            prefixes,
            package_dir: None,
            fallback_if_empty: false,
        };
    }
    if !workspace.specifier_is_undeclared(&probe, importer, load)
        || workspace.has_declared_dependency_with_prefix(prefix, importer)
    {
        return TemplatePrefixTarget::External;
    }
    TemplatePrefixTarget::Undeclared
}
