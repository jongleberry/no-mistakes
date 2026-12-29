fn version_entry(manifest: &serde_json::Value) -> String {
    let entry = ["typings", "types", "main"]
        .into_iter()
        .filter_map(|field| manifest.get(field)?.as_str())
        .find(|value| !value.is_empty())
        .unwrap_or("index");
    normalized_entry(entry)
}

fn normalized_entry(entry: &str) -> String {
    let mut normalized =
        no_mistakes_invocation::RepoPath::slash_portable_display(&normalize_path(Path::new(entry)));
    if entry.ends_with('/') && !normalized.is_empty() && !normalized.ends_with('/') {
        normalized.push('/');
    }
    normalized
}

impl VersionedPackage {
    fn entries(manifest: &serde_json::Value) -> Self {
        let main = manifest
            .get("main")
            .and_then(|v| v.as_str())
            .filter(|path| !path.is_empty())
            .map(normalized_entry)
            .unwrap_or_else(|| "index".to_owned());
        Self {
            entry: version_entry(manifest),
            main,
            ranges: Vec::new(),
        }
    }

    // Search every declaration candidate before starting the JavaScript
    // pass. Each pass uses its own entry and tries files before directories.
    fn lookup(
        &self,
        dir: &Path,
        probe_sibling: bool,
        subpath: Option<&str>,
        paths: Option<&serde_json::Value>,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        [VersionPass::Types, VersionPass::Runtime]
            .into_iter()
            .find_map(|pass| {
                if probe_sibling {
                    if let Some(file) = pass.file(dir, resolve) {
                        return Some(file);
                    }
                }
                let key = subpath.unwrap_or(match pass {
                    VersionPass::Types => &self.entry,
                    VersionPass::Runtime => &self.main,
                });
                let path = normalize_path(&dir.join(key));
                let directory_map = subpath.and(paths);
                if let Some(replacements) = paths
                    .filter(|_| path.starts_with(dir))
                    .and_then(|map| mapped_paths(map, key))
                {
                    return pass.replacements(dir, replacements, directory_map, resolve);
                }
                pass.target(&path, key.ends_with('/'), directory_map, resolve)
                    .or_else(|| {
                        if subpath.is_some() || path == dir.join("index") {
                            return None;
                        }
                        pass.file(&dir.join("index"), resolve)
                    })
            })
    }
}

impl TypeVersions {
    pub fn add_nested_entry(&mut self, dir: &Path, manifest: &serde_json::Value) {
        self.add_package(dir, manifest);
        self.nested_entries
            .insert(dir.to_owned(), VersionedPackage::entries(manifest));
    }

    fn nested_target(
        &self,
        dir: &Path,
        entry: &VersionedPackage,
        importer: &Path,
        probe_sibling: bool,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> VersionTargets {
        if let Some(targets) =
            self.mapped_targets(dir, importer, None, probe_sibling, &mut *resolve)
        {
            return targets;
        }
        let certain = entry.lookup(dir, probe_sibling, None, None, resolve);
        VersionTargets {
            certain,
            possible: Vec::new(),
        }
    }
}

fn mapped_paths(paths: &serde_json::Value, key: &str) -> Option<Vec<(String, bool)>> {
    let paths = paths.as_object()?;
    let (pattern, replacements) = paths
        .iter()
        .filter(|(pattern, _)| crate::ts_resolver::match_alias(pattern, key).is_some())
        .min_by_key(|(pattern, _)| std::cmp::Reverse(pattern.find('*').unwrap_or(usize::MAX)))?;
    let matched = crate::ts_resolver::match_alias(pattern, key)?;
    Some(
        replacements
            .as_array()?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(|path| {
                (
                    path.replacen('*', &matched, 1),
                    has_typescript_extension(Path::new(path)),
                )
            })
            .collect(),
    )
}

impl IndexedWorkspaceMap {
    pub fn has_type_versions(&self) -> bool {
        !self.type_versions.packages.is_empty() || !self.type_versions.conditions.is_empty()
    }

    pub fn with_type_versions(mut self, versions: TypeVersions) -> Self {
        self.type_versions = std::sync::Arc::new(versions);
        self
    }

    fn versioned_type_load(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        mode: TypeScriptResolutionMode,
        conditions: &[String],
    ) -> Option<VersionTargets> {
        let redirect;
        let specifier = if specifier.starts_with('#') {
            redirect = self.nearest_package(importer)?.import_target(
                specifier,
                load,
                conditions,
            )?;
            &redirect
        } else {
            specifier
        };
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self.package_by_name(&name)?;
        let paths = self
            .type_versions
            .targets(package, importer, subpath.as_deref(), mode != TypeScriptResolutionMode::Node10, |base| {
                resolve_workspace_path(base, Some(visible))
            })?;
        Some(paths)
    }
}
