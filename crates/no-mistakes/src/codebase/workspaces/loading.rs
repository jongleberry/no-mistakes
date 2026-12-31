/// Load the workspace map from `root/package.json` or `root/pnpm-workspace.yaml`.
///
/// Returns an empty map if neither file declares workspaces.
///
/// Derives package directories from the shared ignore-aware candidate list.
/// Callers that already have a discovered file list on hand should use
/// [`load_from_files`] directly to avoid repeating discovery.
pub fn load(root: &Path) -> Result<WorkspaceMap> {
    let files = crate::codebase::ts_source::discover_visible_paths(root);
    load_from_files(root, &files)
}

pub fn load_from_files(root: &Path, files: &[PathBuf]) -> Result<WorkspaceMap> {
    load_indexed_from_files(root, files).map(|indexed| WorkspaceMap::clone(&indexed))
}

pub(crate) fn load_indexed_from_files(
    root: &Path,
    files: &[PathBuf],
) -> Result<IndexedWorkspaceMap> {
    load_from_files_with_sources(root, files, WorkspaceSources::Filesystem)
}

#[doc(hidden)]
pub fn load_from_source_store(
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<WorkspaceMap> {
    load_indexed_from_source_store(root, sources).map(|indexed| WorkspaceMap::clone(&indexed))
}

pub(crate) fn load_indexed_from_source_store(
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<IndexedWorkspaceMap> {
    let root = normalize_path(root);
    let files = sources.inventory().paths();
    load_indexed_with_sources(&root, &files, sources)
}

pub(crate) fn load_indexed_with_sources(
    root: &Path,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<IndexedWorkspaceMap> {
    load_from_files_with_sources(root, files, WorkspaceSources::Store(sources))
}

fn load_from_files_with_sources(
    root: &Path,
    files: &[PathBuf],
    sources: WorkspaceSources<'_>,
) -> Result<IndexedWorkspaceMap> {
    workspace_load_metrics!(root);
    let metadata = load_workspace_metadata_from_files(root, files, sources)?;
    let linked_aliases = match sources {
        WorkspaceSources::Store(store) => store.linked_visible_aliases(),
        WorkspaceSources::Filesystem => &[],
    };
    let (workspace_dirs, linked_package_dirs) =
        expand_workspace_globs_with_links(root, &metadata.globs, files, linked_aliases);
    let workspace_dirs = workspace_dirs
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect::<crate::fx::PathSet>();
    let visible = files
        .iter()
        .map(|path| normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let root_manifest = root_file(root, "package.json");
    let mut manifest_paths = visible
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
        .cloned()
        .collect::<Vec<_>>();
    manifest_paths.sort();

    let mut packages = Vec::new();
    let mut reverse_packages = Vec::new();
    let mut require_entries = std::collections::BTreeMap::new();
    let mut typescript_entries = super::workspace_resolution::TypeScriptEntryMap::new();
    let mut manifest_dependency_names = std::collections::BTreeMap::new();
    let mut package_types = std::collections::BTreeMap::new();
    let mut versions = super::workspace_resolution::TypeVersions::default();
    let mut manifest_dirs = std::collections::BTreeSet::new();
    if visible.contains(&root_manifest) {
        manifest_dirs.insert(normalize_path(root));
        package_types.insert(root.to_path_buf(), metadata.root_package_type);
        manifest_dependency_names.insert(
            root_manifest.clone(),
            sorted_dependency_names(&metadata.root_dependency_names),
        );
    }
    for manifest in manifest_paths {
        if manifest == root_manifest {
            continue;
        }
        let dir = manifest
            .parent()
            .map(normalize_path)
            .expect("package manifest has a parent directory");
        let is_workspace = workspace_dirs.contains(&dir);
        manifest_dirs.insert(dir.clone());
        package_types.insert(dir.clone(), None);
        let value = match sources.parse_json(&manifest) {
            Ok(value) => value,
            // Preserve tolerant workspace discovery: one malformed or unreadable
            // package manifest must not hide valid sibling packages.
            Err(_) => continue,
        };
        let package = serde_json::from_value::<PackageJson>((*value).clone()).unwrap_or_default();
        if dir.ancestors().skip(1).any(|p| workspace_dirs.contains(p)) {
            versions.add_nested_entry(&dir, &value);
        }
        package_types.insert(dir.clone(), package.package_type.clone());
        manifest_dependency_names.insert(
            manifest,
            sorted_dependency_names(&package.dependency_names()),
        );
        if is_workspace {
            typescript_entries.insert(
                dir.clone(),
                super::workspace_resolution::TypeScriptPackageManifest {
                    main: package.main.clone(),
                    unbuilt_entry: unbuilt_entry(root, &dir, &package, &visible),
                    main_missing: package.main.as_ref().is_some_and(|main| {
                        !visible.contains(&normalize_path(&dir.join(main)))
                    }),
                    types: package.typings.clone().or_else(|| package.types.clone()),
                },
            );
            // Node10 consumers can use typesVersions even on a modern package.
            versions.add_package(&dir, &value);
            let require_entry = package
                .exports
                .is_none()
                .then(|| resolve_require_entry_with_visibility(&dir, &package, Some(&visible)))
                .flatten();
            let reverse_exports = package.exports.as_ref().map(reverse_target);
            let reverse_imports = package.imports.as_ref().map(reverse_target);
            if reverse_exports != package.exports || reverse_imports != package.imports {
                let reverse = PackageJson {
                    name: package.name.clone(),
                    main: package.main.clone(),
                    module: package.module.clone(),
                    types: package.types.clone(),
                    exports: reverse_exports,
                    imports: reverse_imports,
                    ..Default::default()
                };
                if let Some(projected) = workspace_package_from_json(&dir, reverse, Some(&visible))
                {
                    reverse_packages.push((packages.len(), projected));
                }
            }
            if let Some(runtime) = workspace_package_from_json(&dir, package, Some(&visible)) {
                if let Some(entry) = require_entry {
                    require_entries.insert(dir, entry);
                }
                packages.push(runtime);
            }
        }
    }

    let (root_package, reverse_root_package) =
        root_package_pair(root, metadata.root_package, &visible);

    for package in packages.iter().chain(&root_package) {
        versions.observe_conditions(package);
    }
    if let WorkspaceSources::Store(store) = sources {
        let directories = visible
            .iter()
            .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
            .filter_map(|file| file.parent());
        versions.add_consumer_chains(root, directories, store);
    }
    Ok(IndexedWorkspaceMap::new(
        WorkspaceMap {
            packages,
            root_package,
            manifest_dirs,
        },
        metadata.root_dependency_names,
        manifest_dependency_names,
    )
    .with_reverse_packages(reverse_packages)
    .with_reverse_root_package(reverse_root_package)
    .with_require_entries(require_entries)
    .with_typescript_entries(typescript_entries)
    .with_type_versions(versions)
    .with_package_types(package_types)
    .with_linked_package_dirs(linked_package_dirs))
}

include!("loading_reverse.rs");

include!("unbuilt_entry.rs");
