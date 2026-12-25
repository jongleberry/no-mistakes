impl IndexedWorkspaceMap {
    /// The paths that `specifier` names in a workspace package, best first, without
    /// the extensions and index files that an import may leave out.
    pub fn named_paths(
        &self,
        specifier: &str,
        importing_file: &Path,
        conditions: &[String],
    ) -> Vec<PathBuf> {
        self.named_paths_for_load(
            specifier,
            importing_file,
            WorkspaceLoadKind::Import,
            conditions,
        )
    }

    /// The paths that `specifier` names in a workspace package for `load`, best
    /// first, without the extensions and index files that an import may leave out.
    pub fn named_paths_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                paths.push(base.to_path_buf());
                None
            },
            load,
            false,
            conditions,
        );
        paths
    }

    /// Exact `exports` or `#imports` entries whose key starts with `prefix`,
    /// paired with the target workspace package directory when unbuilt output
    /// should fall back to that package.
    pub fn named_prefix_paths(
        &self,
        prefix: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Vec<(PathBuf, Option<PathBuf>)> {
        const PROBE: &str = "__no_mistakes_prefix_probe__";
        if prefix.starts_with('#') {
            let Some(package) = self.nearest_package(importing_file) else {
                return Vec::new();
            };
            let Some(serde_json::Value::Object(map)) = package.imports.as_ref() else {
                return Vec::new();
            };
            let mut results = Vec::new();
            for key in map
                .keys()
                .filter(|key| !key.contains('*') && key.starts_with(prefix))
            {
                let Some(target) = package.import_target(key, load, conditions) else {
                    continue;
                };
                if target.starts_with("./") {
                    results.push((normalize_path(&package.dir.join(target)), None));
                } else if let Some((name, _)) = package_name_and_subpath(&target) {
                    if let Some(target_pkg) = self
                        .package_by_name(&name)
                        .or_else(|| self.self_referencing_package(&name, Some(importing_file)))
                    {
                        let fallback = Some(normalize_path(&target_pkg.dir));
                        for path in
                            self.named_paths_for_load(&target, importing_file, load, conditions)
                        {
                            results.push((path, fallback.clone()));
                        }
                    }
                }
            }
            return results;
        }
        let probe = format!("{prefix}{PROBE}");
        let Some((name, Some(subpath_probe))) = package_name_and_subpath(&probe) else {
            return Vec::new();
        };
        let Some(subpath_prefix) = subpath_probe.strip_suffix(PROBE) else {
            return Vec::new();
        };
        let Some(package) = self
            .package_by_name(&name)
            .or_else(|| self.self_referencing_package(&name, Some(importing_file)))
        else {
            return Vec::new();
        };
        let Some(serde_json::Value::Object(map)) = package.exports.as_ref() else {
            return Vec::new();
        };
        let fallback = Some(normalize_path(&package.dir));
        map.keys()
            .filter(|key| !key.contains('*') && key.starts_with(subpath_prefix))
            .filter_map(|key| package.subpath_base_for_load(key, load, conditions))
            .map(|base| (normalize_path(&base), fallback.clone()))
            .collect()
    }

    pub(crate) fn resolution_candidates(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                try_resolve_matching(
                    base,
                    |_| true,
                    |candidate| {
                        candidates.insert(candidate.to_path_buf());
                        false
                    },
                )
            },
            load,
            true,
            conditions,
        );
        candidates
    }

    pub(crate) fn visit_candidates_before_target(
        &self,
        specifier: &str,
        (importing_file, conditions): (&Path, &[String]),
        target: Option<&Path>,
        visible_files: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        mut visit: impl FnMut(&Path),
    ) {
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                try_resolve_matching(
                    base,
                    |_| true,
                    |candidate| {
                        if Some(candidate) == target || visible_files.contains_visible(candidate) {
                            return true;
                        }
                        visit(candidate);
                        false
                    },
                )
            },
            load,
            true,
            conditions,
        );
    }
}
