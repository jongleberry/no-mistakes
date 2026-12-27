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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NamedPrefixKind {
    Directory,
    Partial,
    Exact,
}

fn strip_prefix_probe_str<'a>(text: &'a str, probe: &str) -> (&'a str, NamedPrefixKind) {
    let split = text.split_once(probe);
    let before = split.map_or(text, |(b, _)| b);
    let kind = if before.is_empty() || before.ends_with('/') {
        NamedPrefixKind::Directory
    } else if split.is_some() {
        NamedPrefixKind::Partial
    } else {
        NamedPrefixKind::Exact
    };
    (before, kind)
}

impl IndexedWorkspaceMap {
    /// Exact and narrower wildcard `exports` or `#imports` entries whose key
    /// prefix starts with `prefix`, returning `(path, kind, fallback_dir)`.
    pub fn named_prefix_paths(
        &self,
        prefix: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Vec<(PathBuf, NamedPrefixKind, Option<PathBuf>)> {
        const PROBE: &str = "__no_mistakes_prefix_probe__";
        if prefix.starts_with('#') {
            return self.named_import_prefix_paths(prefix, importing_file, load, conditions, PROBE);
        }
        let Some((name, Some(subpath_prefix))) = package_name_and_subpath(prefix) else {
            return Vec::new();
        };
        let Some(package) = self
            .package_by_name(&name)
            .or_else(|| self.self_referencing_package(&name, Some(importing_file)))
        else {
            return Vec::new();
        };
        let Some((exports, map)) = package
            .exports
            .as_ref()
            .and_then(|exports| exports.as_object().map(|map| (exports, map)))
        else {
            return Vec::new();
        };
        let fallback = Some(normalize_path(&package.dir));
        let mut results = Vec::new();
        for key in map.keys() {
            let Some(key_probe) = prefix_match_key(key, &subpath_prefix, PROBE) else {
                continue;
            };
            let Some(raw) = conditional_subpath(exports, &key_probe, load, conditions) else {
                continue;
            };
            let (before, kind) = strip_prefix_probe_str(&raw, PROBE);
            results.push((normalize_path(&package.dir.join(before)), kind, fallback.clone()));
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
    ) -> Vec<(PathBuf, NamedPrefixKind, Option<PathBuf>)> {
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
                let (before, kind) = strip_prefix_probe_str(&target, probe);
                results.push((normalize_path(&package.dir.join(before)), kind, None));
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
                    let (before, kind) = strip_prefix_probe_str(&raw, probe);
                    results.push((normalize_path(&target_pkg.dir.join(before)), kind, fallback));
                }
            } else {
                for path in self.named_paths_for_load(&target, importing_file, load, conditions) {
                    results.push((path, NamedPrefixKind::Exact, fallback.clone()));
                }
            }
        }
        results
    }
}
