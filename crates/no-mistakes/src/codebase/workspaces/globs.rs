pub fn load_workspace_globs(root: &Path) -> Result<Vec<String>> {
    let files = crate::codebase::ts_source::discover_visible_paths(root);
    load_workspace_globs_from_files(root, &files)
}

#[doc(hidden)]
pub fn load_workspace_globs_from_files(root: &Path, files: &[PathBuf]) -> Result<Vec<String>> {
    Ok(load_workspace_metadata_from_files(root, files, WorkspaceSources::Filesystem)?.globs)
}

#[doc(hidden)]
pub fn load_workspace_globs_from_source_store(
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<String>> {
    let files = sources.inventory().paths();
    Ok(load_workspace_metadata_from_files(root, &files, WorkspaceSources::Store(sources))?.globs)
}

struct WorkspaceMetadata {
    globs: Vec<String>,
    root_dependency_names: std::collections::HashSet<String>,
    root_package_type: Option<String>,
    root_package: Option<PackageJson>,
}

fn load_workspace_metadata_from_files(
    root: &Path,
    files: &[PathBuf],
    sources: WorkspaceSources<'_>,
) -> Result<WorkspaceMetadata> {
    let visible = files
        .iter()
        .map(|path| normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let pnpm_path = root_file(root, "pnpm-workspace.yaml");
    if visible.contains(&pnpm_path) {
        let content = sources.read(&pnpm_path)?;
        let resolved = resolve_pnpm_include(root, &content, |path| sources.read(path).ok())?;
        if resolved.packages_invalid {
            return Err(anyhow::Error::msg(
                "pnpm-workspace.yaml packages field must be a list of strings",
            ));
        }
        let root_package = load_optional_root_package(root, &visible, sources);
        let root_dependency_names = root_package
            .as_ref()
            .map_or_else(std::collections::HashSet::new, PackageJson::dependency_names);
        let root_package_type = root_package
            .as_ref()
            .and_then(|package| package.package_type.clone());
        let globs = match resolved.packages {
            PackageGlobs::DefaultStar => vec!["*".to_string()],
            PackageGlobs::List(globs) => globs,
            // Claimed twice. An empty list is not the omitted-packages default.
            PackageGlobs::Conflict => Vec::new(),
        };
        return Ok(WorkspaceMetadata {
            globs,
            root_dependency_names,
            root_package_type,
            root_package,
        });
    }

    let pkg_path = root_file(root, "package.json");
    if visible.contains(&pkg_path) {
        let value = sources.parse_json(&pkg_path)?;
        let root_pkg: PackageJson = serde_json::from_value((*value).clone())?;
        let root_dependency_names = root_pkg.dependency_names();
        let root_package_type = root_pkg.package_type.clone();

        let workspace_globs = match &root_pkg.workspaces {
            Some(WorkspacesField::Array(globs)) => globs.clone(),
            Some(WorkspacesField::Object { packages }) => packages.clone(),
            None => Vec::new(),
        };
        return Ok(WorkspaceMetadata {
            globs: workspace_globs,
            root_dependency_names,
            root_package_type,
            root_package: Some(root_pkg),
        });
    }

    Ok(WorkspaceMetadata {
        globs: Vec::new(),
        root_dependency_names: std::collections::HashSet::new(),
        root_package_type: None,
        root_package: None,
    })
}

fn load_optional_root_package(
    root: &Path,
    visible: &crate::fx::PathSet,
    sources: WorkspaceSources<'_>,
) -> Option<PackageJson> {
    let pkg_path = root_file(root, "package.json");
    if !visible.contains(&pkg_path) {
        return None;
    }
    sources
        .parse_json(&pkg_path)
        .ok()
        .and_then(|value| serde_json::from_value::<PackageJson>((*value).clone()).ok())
}

#[cfg(test)]
fn expand_workspace_globs_from_files(
    root: &Path,
    glob_strs: &[String],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    expand_workspace_globs_with_links(root, glob_strs, files, None).0
}

fn expand_workspace_globs_with_links(
    root: &Path,
    glob_strs: &[String],
    files: &[PathBuf],
    links: Option<&crate::codebase::dependencies::graph::LinkedInputs>,
) -> (
    Vec<PathBuf>,
    std::collections::BTreeMap<PathBuf, Vec<PathBuf>>,
) {
    let include = no_mistakes_rule_kernel::workspace_glob::WorkspaceGlobSet::build_lossy(
        glob_strs, false,
    );
    let exclude = no_mistakes_rule_kernel::workspace_glob::WorkspaceGlobSet::build_lossy(
        glob_strs, true,
    );

    let mut dirs = Vec::new();
    let mut linked_dirs: std::collections::BTreeMap<PathBuf, Vec<PathBuf>> =
        std::collections::BTreeMap::new();
    for path in files {
        if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
            continue;
        }
        let Some(dir) = path.parent() else {
            continue;
        };
        if let Ok(rel) = dir.strip_prefix(root) {
            if include.is_match_path(rel) && !exclude.is_match_path(rel) {
                dirs.push(dir.to_path_buf());
                continue;
            }
        }
        let Some(links) = links else {
            continue;
        };
        let normalized_dir = normalize_path(dir);
        for alias in links.directory_aliases(&normalized_dir) {
            let Ok(rel) = alias.strip_prefix(root) else {
                continue;
            };
            if include.is_match_path(rel) && !exclude.is_match_path(rel) {
                dirs.push(dir.to_path_buf());
                let entry = linked_dirs.entry(normalized_dir.clone()).or_default();
                links.project_walk(&alias, false, |link| entry.push(link.to_path_buf()));
            }
        }
    }
    for links in linked_dirs.values_mut() {
        links.sort();
        links.dedup();
    }
    dirs.sort();
    dirs.dedup();
    (dirs, linked_dirs)
}
