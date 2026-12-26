fn version_entry(manifest: &serde_json::Value) -> String {
    let entry = ["typings", "types", "main"]
        .into_iter()
        .filter_map(|field| manifest.get(field)?.as_str())
        .find(|value| !value.is_empty())
        .unwrap_or("index");
    normalized_entry(entry)
}

fn normalized_entry(entry: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(&normalize_path(Path::new(entry)))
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

    // An exact replacement succeeds during the declaration pass even if
    // it names JavaScript. Only inferred runtime siblings need a main retry.
    fn declaration_hit(
        &self,
        target: &Path,
        dir: &Path,
        paths: Option<&serde_json::Value>,
    ) -> bool {
        if matches!(
            target.extension().and_then(|s| s.to_str()),
            Some("ts" | "tsx" | "cts" | "mts")
        ) {
            return true;
        }
        paths
            .and_then(|map| mapped_paths(map, &self.entry))
            .is_some_and(|entries| {
                entries
                    .into_iter()
                    .any(|(path, exact)| exact && normalize_path(&dir.join(path)) == target)
            })
    }

    // The runtime pass starts from main and matches its own version key.
    fn with_main(
        &self,
        target: Option<PathBuf>,
        dir: &Path,
        subpath: Option<&str>,
        paths: Option<&serde_json::Value>,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        let main = &self.main;
        if subpath.is_some()
            || target
                .as_deref()
                .is_some_and(|p| self.declaration_hit(p, dir, paths))
        {
            return target;
        }
        let mut runtime = |path: &Path| runtime_candidate(path, resolve);
        let path = normalize_path(&dir.join(main));
        if let Some(replacements) = paths
            .filter(|_| path.starts_with(dir))
            .and_then(|map| mapped_paths(map, main))
        {
            return versioned_replacement(dir, replacements, None, &mut runtime);
        }
        versioned_default(&path, dir, None, &mut runtime)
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
        let path = normalize_path(&dir.join(&entry.entry));
        let primary = versioned_default(&path, dir, None, resolve);
        let certain = entry.with_main(primary, dir, None, None, resolve);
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
