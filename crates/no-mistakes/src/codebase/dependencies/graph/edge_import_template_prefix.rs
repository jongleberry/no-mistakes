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

struct TemplatePathIndex<'a> {
    graph_files: &'a GraphFiles,
    visible: OnceLock<Vec<String>>,
    indexable: OnceLock<Vec<String>>,
}

impl<'a> TemplatePathIndex<'a> {
    fn new(graph_files: &'a GraphFiles) -> Self {
        Self {
            graph_files,
            visible: OnceLock::new(),
            indexable: OnceLock::new(),
        }
    }

    fn visible_paths(&self) -> &[String] {
        self.visible.get_or_init(|| {
            let mut paths: Vec<String> = self
                .graph_files
                .iter_visible()
                .map(|path| normalized_slash_path(path))
                .collect();
            paths.sort_unstable();
            paths.dedup();
            paths
        })
    }

    fn indexable_paths(&self) -> &[String] {
        self.indexable.get_or_init(|| {
            let mut paths: Vec<String> = self
                .graph_files
                .indexable()
                .iter()
                .map(|path| normalized_slash_path(path))
                .collect();
            paths.sort_unstable();
            paths.dedup();
            paths
        })
    }

    fn has_visible_prefix(&self, prefix: &str, exclude: &str) -> bool {
        has_sorted_prefix(self.visible_paths(), prefix, exclude)
    }

    fn has_indexable_prefix(&self, prefix: &str, exclude: &str) -> bool {
        has_sorted_prefix(self.indexable_paths(), prefix, exclude)
    }
}

fn has_sorted_prefix(paths: &[String], prefix: &str, exclude: &str) -> bool {
    let start = paths.partition_point(|path| path.as_str() < prefix);
    paths[start..]
        .iter()
        .take_while(|path| path.starts_with(prefix))
        .any(|path| path.as_str() != exclude)
}

fn dir_prefix(dir: &Path) -> String {
    let mut slash = normalized_slash_path(dir);
    if !slash.ends_with('/') {
        slash.push('/');
    }
    slash
}

fn classify_template_prefix(
    importer: &Path,
    prefix: &str,
    kind: ImportKind,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    template_index: &TemplatePathIndex<'_>,
) -> TemplatePrefixTarget {
    let probe = format!("{prefix}{TEMPLATE_PROBE}");
    let load = WorkspaceLoadKind::from(kind);
    let conditions = resolver.custom_conditions(importer);
    let importer_slash = normalized_slash_path(importer);
    let mut prefixes = Vec::new();
    let ts_prefix_paths: Vec<String> = resolver
        .mapped_prefix_paths(prefix, importer)
        .into_iter()
        .map(|path| normalized_slash_path(&path))
        .collect();
    let matches_wildcard_paths = resolver.matches_paths_alias(&probe, importer);
    let is_paths_alias = matches_wildcard_paths || !ts_prefix_paths.is_empty();
    let ts_wildcard_paths: Vec<String> = resolver
        .mapped_paths(&probe, importer)
        .into_iter()
        .filter_map(|path| strip_template_probe(&path))
        .collect();
    if is_paths_alias {
        prefixes.extend(ts_wildcard_paths.iter().cloned());
    } else {
        prefixes.extend(
            ts_wildcard_paths
                .iter()
                .filter(|mapped| template_index.has_indexable_prefix(mapped, &importer_slash))
                .cloned(),
        );
    }
    prefixes.extend(ts_prefix_paths);
    let package_dir = if !workspace.imports_external_package(&probe, importer, load) {
        workspace
            .target_package_for_specifier(&probe, importer, load, conditions)
            .map(|pkg| {
                let pkg_dir = crate::codebase::ts_resolver::normalize_path(&pkg.dir);
                let wildcard: Vec<String> = workspace
                    .named_paths_for_load(&probe, importer, load, conditions)
                    .into_iter()
                    .filter_map(|path| strip_template_probe(&path))
                    .collect();
                let wildcard_matched = wildcard
                    .iter()
                    .any(|mapped| template_index.has_visible_prefix(mapped, &importer_slash));
                if !wildcard.is_empty() && !wildcard_matched {
                    prefixes.push(dir_prefix(&pkg_dir));
                }
                prefixes.extend(wildcard);
                for (path, fallback_dir) in
                    workspace.named_prefix_paths(prefix, importer, load, conditions)
                {
                    let slash = normalized_slash_path(&path);
                    if let Some(dir) = fallback_dir
                        .filter(|_| !template_index.has_visible_prefix(&slash, &importer_slash))
                    {
                        prefixes.push(dir_prefix(&dir));
                    } else {
                        prefixes.push(slash);
                    }
                }
                pkg_dir
            })
    } else {
        None
    };
    prefixes.extend(
        workspace
            .workspace_packages_with_prefix(prefix)
            .into_iter()
            .map(|pkg| dir_prefix(&pkg.dir)),
    );
    if is_paths_alias || package_dir.is_some() || !prefixes.is_empty() {
        prefixes.sort();
        prefixes.dedup();
        let has_visible_match = prefixes
            .iter()
            .any(|mapped| template_index.has_visible_prefix(mapped, &importer_slash));
        let ts_wildcard_unmatched = matches_wildcard_paths
            && !ts_wildcard_paths
                .iter()
                .any(|mapped| template_index.has_visible_prefix(mapped, &importer_slash));
        let fallback_all = package_dir.is_none()
            && (ts_wildcard_unmatched || !has_visible_match)
            && is_paths_alias
            && workspace.specifier_is_undeclared(&probe, importer, load)
            && !workspace.has_declared_dependency_with_prefix(prefix, importer);
        return TemplatePrefixTarget::Prefixes {
            prefixes,
            package_dir,
            fallback_all,
        };
    }
    if !workspace.specifier_is_undeclared(&probe, importer, load)
        || workspace.has_declared_dependency_with_prefix(prefix, importer)
    {
        return TemplatePrefixTarget::External;
    }
    TemplatePrefixTarget::Undeclared
}

#[cfg(test)]
#[path = "edge_import_template_prefix_tests.rs"]
mod edge_import_template_prefix_tests;
