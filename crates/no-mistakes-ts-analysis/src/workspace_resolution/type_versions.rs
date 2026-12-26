use nodejs_semver::{Range, Version};
use std::collections::BTreeMap;

/// Ordered package paths and the installed compiler of each consumer package.
#[derive(Debug, Default)]
pub struct TypeVersions {
    packages: BTreeMap<PathBuf, VersionedPackage>,
    nested_entries: BTreeMap<PathBuf, String>,
    compilers: BTreeMap<PathBuf, Option<Version>>,
    gaps: std::sync::Mutex<BTreeMap<PathBuf, BTreeMap<String, Vec<PathBuf>>>>,
}

#[derive(Debug)]
struct VersionedPackage {
    entry: String,
    main: String,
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
        let entry = version_entry(manifest);
        let main = manifest
            .get("main")
            .and_then(|v| v.as_str())
            .filter(|path| !path.is_empty())
            .map(normalized_entry)
            .unwrap_or_else(|| "index".to_owned());
        self.packages.insert(
            dir.to_path_buf(),
            VersionedPackage {
                entry,
                main,
                ranges,
            },
        );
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
        // The public export map owns subpaths even when a nested manifest exists.
        if package.exports.is_some() {
            return None;
        }
        if let Some(path) = subpath {
            let dir = normalize_path(&package.dir.join(path));
            if let Some(entry) = self.nested_entries.get(&dir) {
                return Some(self.nested_target(&dir, entry, importer, &mut resolve));
            }
        }
        self.mapped_targets(&package.dir, importer, subpath, resolve)
    }

    fn mapped_targets(
        &self,
        dir: &Path,
        importer: &Path,
        subpath: Option<&str>,
        mut resolve: impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<VersionTargets> {
        let data = self.packages.get(dir)?;
        let version = importer
            .ancestors()
            .skip(1)
            .find_map(|dir| self.compilers.get(dir))
            .and_then(Option::as_ref);
        let key = subpath.map_or(data.entry.as_str(), |path| {
            path.strip_prefix("./").unwrap_or(path)
        });
        let fallback = || normalize_path(&dir.join(key));
        let mut possible = Vec::new();
        for (index, (range, universal, paths)) in data.ranges.iter().enumerate() {
            if version.is_some_and(|v| !range.satisfies_with_prerelease(v, true)) {
                continue;
            }
            let mapped = fallback()
                .starts_with(dir)
                .then(|| mapped_paths(paths, key))
                .flatten();
            let target = match mapped {
                Some(replacements) => {
                    versioned_replacement(dir, replacements, subpath.map(|_| paths), &mut resolve)
                }
                None if subpath.is_some() => {
                    probe_versioned_subpath(&fallback(), paths, &mut resolve)
                }
                None => versioned_default(&fallback(), dir, subpath, &mut resolve),
            };
            let target = data.with_main(target, dir, subpath, Some(paths), &mut resolve);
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
        let default = versioned_default(&fallback(), dir, subpath, &mut resolve);
        possible.extend(data.with_main(default, dir, subpath, None, &mut resolve));
        possible.sort();
        possible.dedup();
        Some(VersionTargets {
            certain: None,
            possible,
        })
    }
}

include!("version_mappings.rs");
