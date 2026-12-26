fn version_entry(manifest: &serde_json::Value) -> String {
    let entry = ["typings", "types", "main"]
        .into_iter()
        .filter_map(|field| manifest.get(field)?.as_str())
        .find(|value| !value.is_empty())
        .unwrap_or("index");
    no_mistakes_invocation::RepoPath::slash_portable_display(&normalize_path(Path::new(entry)))
}

impl TypeVersions {
    pub fn add_nested_entry(&mut self, dir: &Path, manifest: &serde_json::Value) {
        self.add_package(dir, manifest);
        self.nested_entries
            .insert(dir.to_owned(), version_entry(manifest));
    }

    fn nested_target(
        &self,
        dir: &Path,
        entry: &str,
        importer: &Path,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> VersionTargets {
        if let Some(file) = probe_versioned_file(dir, resolve) {
            return VersionTargets {
                certain: Some(file),
                possible: Vec::new(),
            };
        }
        if let Some(targets) = self.mapped_targets(dir, importer, None, &mut *resolve) {
            return targets;
        }
        // A subpackage ends the parent map lookup, even if it has no entry.
        let certain = probe_versioned_target(&normalize_path(&dir.join(entry)), resolve)
            .or_else(|| probe_versioned_target(&dir.join("index"), resolve))
            .or_else(|| resolve(dir));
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
                    explicit_replacement(Path::new(path)),
                )
            })
            .collect(),
    )
}

impl IndexedWorkspaceMap {
    pub fn has_type_versions(&self) -> bool {
        !self.type_versions.packages.is_empty()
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
        conditions: &[String],
    ) -> Option<VersionTargets> {
        let redirect;
        let specifier = if specifier.starts_with('#') {
            redirect = self.nearest_package(importer)?.import_target(
                specifier,
                WorkspaceLoadKind::Type,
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
            .targets(package, importer, subpath.as_deref(), |base| {
                resolve_workspace_path(base, Some(visible))
            })?;
        Some(paths)
    }
}
