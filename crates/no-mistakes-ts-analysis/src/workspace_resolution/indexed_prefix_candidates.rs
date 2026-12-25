fn prefix_match_key(key: &str, prefix: &str, probe: &str) -> Option<String> {
    match key.split_once('*') {
        None if key.starts_with(prefix) => Some(key.to_owned()),
        Some((before, after))
            if before.starts_with(prefix) && (before.len() > prefix.len() || !after.is_empty()) =>
        {
            Some(key.replace('*', probe))
        }
        _ => None,
    }
}

fn strip_prefix_probe_str<'a>(text: &'a str, probe: &str) -> (&'a str, bool) {
    let before = text.split_once(probe).map_or(text, |(b, _)| b);
    (before, before.is_empty() || before.ends_with('/'))
}

impl IndexedWorkspaceMap {
    /// Exact and narrower wildcard `exports` or `#imports` entries whose key
    /// prefix starts with `prefix`, returning `(path, is_dir, fallback_dir)`.
    pub fn named_prefix_paths(
        &self,
        prefix: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Vec<(PathBuf, bool, Option<PathBuf>)> {
        const PROBE: &str = "__no_mistakes_prefix_probe__";
        if prefix.starts_with('#') {
            return self.named_import_prefix_paths(prefix, importing_file, load, conditions, PROBE);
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
        let Some(exports) = package.exports.as_ref() else {
            return Vec::new();
        };
        let Some(map) = exports.as_object() else {
            return Vec::new();
        };
        let fallback = Some(normalize_path(&package.dir));
        let mut results = Vec::new();
        for key in map.keys() {
            let Some(key_probe) = prefix_match_key(key, subpath_prefix, PROBE) else {
                continue;
            };
            let Some(raw) = conditional_subpath(exports, &key_probe, load, conditions) else {
                continue;
            };
            let (before, is_dir) = strip_prefix_probe_str(&raw, PROBE);
            results.push((normalize_path(&package.dir.join(before)), is_dir, fallback.clone()));
        }
        results
    }

    fn named_import_prefix_paths(
        &self,
        prefix: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
        probe: &str,
    ) -> Vec<(PathBuf, bool, Option<PathBuf>)> {
        let Some(package) = self.nearest_package(importing_file) else {
            return Vec::new();
        };
        let Some(serde_json::Value::Object(map)) = package.imports.as_ref() else {
            return Vec::new();
        };
        let mut results = Vec::new();
        for key in map.keys() {
            let Some(key_probe) = prefix_match_key(key, prefix, probe) else {
                continue;
            };
            let Some(target) = package.import_target(&key_probe, load, conditions) else {
                continue;
            };
            if target.starts_with("./") {
                let (before, is_dir) = strip_prefix_probe_str(&target, probe);
                results.push((
                    normalize_path(&package.dir.join(before)),
                    is_dir,
                    Some(normalize_path(&package.dir)),
                ));
                continue;
            }
            let Some((name, subpath)) = package_name_and_subpath(&target) else {
                continue;
            };
            let Some(target_pkg) = self
                .package_by_name(&name)
                .or_else(|| self.self_referencing_package(&name, Some(importing_file)))
            else {
                continue;
            };
            let fallback = Some(normalize_path(&target_pkg.dir));
            if let Some(subpath) = subpath {
                let raw = if let Some(exports) = target_pkg.exports.as_ref() {
                    conditional_subpath(exports, &subpath, load, conditions)
                } else {
                    subpath.strip_prefix("./").map(str::to_owned)
                };
                if let Some(raw) = raw {
                    let (before, is_dir) = strip_prefix_probe_str(&raw, probe);
                    results.push((normalize_path(&target_pkg.dir.join(before)), is_dir, fallback));
                }
            } else {
                for path in self.named_paths_for_load(&target, importing_file, load, conditions) {
                    results.push((path, false, fallback.clone()));
                }
            }
        }
        results
    }
}
