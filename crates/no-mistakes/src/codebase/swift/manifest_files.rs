use std::path::{Path, PathBuf};

/// Parsed Swift toolchain version (`MAJOR`, `MAJOR.MINOR`, or `MAJOR.MINOR.PATCH`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SwiftToolchainVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SwiftToolchainVersion {
    pub(crate) fn parse(raw: &str) -> Result<Self, String> {
        let mut parts = raw.split('.');
        let major = parse_component(parts.next(), raw)?;
        let minor = match parts.next() {
            Some(part) => parse_component(Some(part), raw)?,
            None => 0,
        };
        let patch = match parts.next() {
            Some(part) => parse_component(Some(part), raw)?,
            None => 0,
        };
        if parts.next().is_some() {
            return Err(invalid_version_message(raw));
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    /// SwiftPM version-specific manifest lookup order for this toolchain:
    /// `Package@swift-M.m.p.swift`, `Package@swift-M.m.swift`, `Package@swift-M.swift`,
    /// then `Package.swift`.
    pub(crate) fn manifest_candidates(self, package_root: &Path) -> [PathBuf; 4] {
        [
            package_root.join(format!(
                "Package@swift-{}.{}.{}.swift",
                self.major, self.minor, self.patch
            )),
            package_root.join(format!("Package@swift-{}.{}.swift", self.major, self.minor)),
            package_root.join(format!("Package@swift-{}.swift", self.major)),
            package_root.join("Package.swift"),
        ]
    }
}

fn parse_component(part: Option<&str>, raw: &str) -> Result<u64, String> {
    let Some(part) = part else {
        return Err(invalid_version_message(raw));
    };
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_version_message(raw));
    }
    part.parse::<u64>()
        .map_err(|_| invalid_version_message(raw))
}

fn invalid_version_message(raw: &str) -> String {
    format!(
        "tests.swift.toolchainVersion must be a Swift version like \"5.10\", \"6.0\", or \"6.0.1\" (got \"{raw}\")"
    )
}

/// Returns true for `Package.swift` and SwiftPM versioned manifests (`Package@swift-*.swift`).
pub(crate) fn is_swift_manifest_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_swift_manifest_name)
}

pub(crate) fn is_swift_manifest_name(name: &str) -> bool {
    name == "Package.swift"
        || name
            .strip_prefix("Package@swift-")
            .and_then(|rest| rest.strip_suffix(".swift"))
            .is_some_and(|version| !version.is_empty())
}

pub(crate) fn is_versioned_swift_manifest(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name != "Package.swift" && is_swift_manifest_name(name))
}

/// Returns the manifest paths belonging to `package` that are visible in `all_files`.
pub(crate) fn visible_package_manifests(
    package: &super::SwiftPackageFacts,
    all_files: &[PathBuf],
) -> Vec<PathBuf> {
    let mut manifests = if package.manifest_paths.is_empty() {
        vec![package.package_root.join("Package.swift")]
    } else {
        package.manifest_paths.clone()
    };
    manifests.retain(|manifest| all_files.contains(manifest));
    manifests
}

/// Lists visible manifest files directly under `package_root`, ordered deterministically
/// with `Package.swift` first and versioned manifests sorted by numeric version ascending.
pub(crate) fn discover_manifest_paths(package_root: &Path, all_files: &[PathBuf]) -> Vec<PathBuf> {
    let mut manifests: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.parent() == Some(package_root) && is_swift_manifest_file(path))
        .cloned()
        .collect();
    manifests.sort_by_key(|a| manifest_sort_key(a));
    manifests.dedup();
    manifests
}

/// Picks the manifest SwiftPM would load for `toolchain_version` when configured
/// (`Package@swift-M.m.p.swift` -> `Package@swift-M.m.swift` -> `Package@swift-M.swift`
/// -> `Package.swift`). Without a configured toolchain version, picks `Package.swift`
/// when present, otherwise falls back to the highest-versioned `Package@swift-*.swift`.
pub(crate) fn select_primary_manifest(
    package_root: &Path,
    manifests: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
) -> Option<PathBuf> {
    if let Some(version) = toolchain_version {
        for candidate in version.manifest_candidates(package_root) {
            if manifests.iter().any(|path| path == &candidate) {
                return Some(candidate);
            }
        }
        return None;
    }
    let default = package_root.join("Package.swift");
    if manifests.iter().any(|path| path == &default) {
        return Some(default);
    }
    manifests.last().cloned()
}

pub(super) fn resolve_package_manifest(
    package_root: &Path,
    manifest_paths: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<PathBuf> {
    if !manifest_paths.is_empty() {
        return select_primary_manifest(package_root, manifest_paths, toolchain_version);
    }
    if let Some(version) = toolchain_version {
        return version
            .manifest_candidates(package_root)
            .into_iter()
            .find(|c| {
                crate::codebase::ts_source::SourceStore::read_prepared_or_open(sources, c).is_ok()
            });
    }
    Some(package_root.join("Package.swift"))
}

/// Selects the active manifest under `package_root` using visible-path discovery
/// when no pre-discovered file inventory is available (for example, resolving a
/// `Package.resolved` seed).
pub(crate) fn select_primary_manifest_on_disk(
    package_root: &Path,
    toolchain_version: Option<&str>,
) -> PathBuf {
    let parsed_version = toolchain_version.and_then(|v| SwiftToolchainVersion::parse(v).ok());
    let visible = crate::codebase::ts_source::discover_visible_paths(package_root);
    let discovered = discover_manifest_paths(package_root, &visible);
    select_primary_manifest(package_root, &discovered, parsed_version)
        .unwrap_or_else(|| package_root.join("Package.swift"))
}

fn manifest_sort_key(path: &Path) -> (u8, Vec<u64>, String) {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name == "Package.swift" {
        return (0, Vec::new(), name.to_string());
    }
    let version_str = name
        .strip_prefix("Package@swift-")
        .and_then(|rest| rest.strip_suffix(".swift"))
        .unwrap_or(name);
    let parts = version_str
        .split('.')
        .filter_map(|part| part.parse::<u64>().ok())
        .collect();
    (1, parts, name.to_string())
}
