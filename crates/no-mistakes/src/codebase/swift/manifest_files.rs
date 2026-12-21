use std::path::{Path, PathBuf};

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
pub(super) fn discover_manifest_paths(package_root: &Path, all_files: &[PathBuf]) -> Vec<PathBuf> {
    let mut manifests: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.parent() == Some(package_root) && is_swift_manifest_file(path))
        .cloned()
        .collect();
    manifests.sort_by_key(|a| manifest_sort_key(a));
    manifests.dedup();
    manifests
}

/// Picks `Package.swift` when present; otherwise falls back to the highest-versioned
/// `Package@swift-*.swift` manifest.
pub(super) fn select_primary_manifest(
    package_root: &Path,
    manifests: &[PathBuf],
) -> Option<PathBuf> {
    let default = package_root.join("Package.swift");
    if manifests.iter().any(|path| path == &default) {
        return Some(default);
    }
    manifests.last().cloned()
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
