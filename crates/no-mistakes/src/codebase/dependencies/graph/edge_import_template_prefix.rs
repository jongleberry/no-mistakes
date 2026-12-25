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
        prefixes.extend(
            mapped.filter(|mapped| template_index.has_indexable_prefix(mapped, &importer_slash)),
        );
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
    prefixes.extend(
        workspace
            .workspace_packages_with_prefix(prefix)
            .into_iter()
            .map(|pkg| {
                let mut dir = normalized_slash_path(&pkg.dir);
                if !dir.ends_with('/') {
                    dir.push('/');
                }
                dir
            }),
    );
    if is_paths_alias || package_dir.is_some() || !prefixes.is_empty() {
        prefixes.sort();
        prefixes.dedup();
        let has_visible_match = prefixes
            .iter()
            .any(|mapped| template_index.has_visible_prefix(mapped, &importer_slash));
        let fallback_if_empty = !has_visible_match
            && (is_paths_alias || package_dir.is_some())
            && workspace.specifier_is_undeclared(&probe, importer, load)
            && !workspace.has_declared_dependency_with_prefix(prefix, importer);
        return TemplatePrefixTarget::Prefixes {
            prefixes,
            package_dir,
            fallback_if_empty,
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
