use nodejs_semver::{Range, Version};
use std::collections::BTreeMap;

/// Ordered package paths and the installed compiler of each consumer package.
#[derive(Debug, Default)]
pub struct TypeVersions {
    packages: BTreeMap<PathBuf, VersionedPackage>,
    compilers: BTreeMap<PathBuf, Option<Version>>,
    gaps: std::sync::Mutex<BTreeMap<PathBuf, BTreeMap<String, Vec<PathBuf>>>>,
}

#[derive(Debug)]
struct VersionedPackage {
    entry: String,
    ranges: Vec<(Range, bool, serde_json::Value)>,
}

struct VersionTargets {
    certain: Option<PathBuf>,
    possible: Vec<PathBuf>,
}

impl TypeVersions {
    pub fn add_package(&mut self, dir: &Path, manifest: &serde_json::Value) {
        let Some(map) = manifest
            .get("typesVersions")
            .and_then(|value| value.as_object())
        else {
            return;
        };
        // Object.keys enumerates canonical array indices before other keys.
        let mut ordered: Vec<_> = map.iter().collect();
        ordered.sort_by_key(|(key, _)| {
            key.parse::<u32>()
                .ok()
                .filter(|n| n.to_string() == **key)
                .unwrap_or(u32::MAX)
        });
        let ranges: Vec<_> = ordered
            .into_iter()
            .filter_map(|(key, value)| {
                Some((Range::parse(key).ok()?, key.trim() == "*", value.clone()))
            })
            .collect();
        if ranges.is_empty() {
            return;
        }
        let entry = manifest
            .get("typings")
            .or_else(|| manifest.get("types"))
            .or_else(|| manifest.get("main"))
            .and_then(|value| value.as_str())
            .unwrap_or("index");
        let entry = entry.strip_prefix("./").unwrap_or(entry).to_owned();
        self.packages
            .insert(dir.to_path_buf(), VersionedPackage { entry, ranges });
    }

    pub fn add_consumer(&mut self, dir: &Path, sources: &dyn crate::source_access::SourceAccess) {
        if self.packages.is_empty() {
            return;
        }
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(
            dir,
            "node_modules/typescript/package.json",
        );
        let manifest = sources.parse_json_path(&path);
        if matches!(&manifest, Err(crate::source_access::JsonLoadError::Io(err)) if err.kind() == std::io::ErrorKind::NotFound)
        {
            return;
        }
        let version = manifest
            .ok()
            .and_then(|manifest| Version::parse(manifest.get("version")?.as_str()?).ok());
        self.compilers.insert(dir.to_path_buf(), version);
    }

    fn targets(
        &self,
        package: &WorkspacePackage,
        importer: &Path,
        subpath: Option<&str>,
        mut resolve: impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<VersionTargets> {
        let data = self.packages.get(&package.dir)?;
        let version = importer
            .ancestors()
            .skip(1)
            .find_map(|dir| self.compilers.get(dir))
            .and_then(Option::as_ref);
        let key = subpath.map_or(data.entry.as_str(), |path| {
            path.strip_prefix("./").unwrap_or(path)
        });
        let fallback = || normalize_path(&package.dir.join(key));
        let mut possible = Vec::new();
        for (index, (range, universal, paths)) in data.ranges.iter().enumerate() {
            if version.is_some_and(|v| !range.satisfies_with_prerelease(v, true)) {
                continue;
            }
            let mapped = fallback()
                .starts_with(&package.dir)
                .then(|| mapped_paths(paths, key))
                .flatten();
            let target = match mapped {
                Some(paths) => versioned_replacement(&package.dir, paths, &mut resolve),
                None => versioned_default(&fallback(), package, subpath, &mut resolve),
            };
            if version.is_some() || *universal {
                // A missing file in an earlier range still makes the outcome
                // compiler-dependent, even if only the wildcard has a file.
                if version.is_some() || index == 0 {
                    return Some(VersionTargets {
                        certain: target,
                        possible,
                    });
                }
                possible.extend(target);
                possible.sort();
                possible.dedup();
                return Some(VersionTargets {
                    certain: None,
                    possible,
                });
            }
            possible.extend(target);
        }
        if version.is_some() {
            return None;
        }
        possible.extend(versioned_default(
            &fallback(),
            package,
            subpath,
            &mut resolve,
        ));
        possible.sort();
        possible.dedup();
        Some(VersionTargets {
            certain: None,
            possible,
        })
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
            .map(|path| (path.replacen('*', &matched, 1), explicit_js_target(path)))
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
