use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn parse_package(
    root: &Path,
    package: &str,
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
) -> Option<super::SwiftPackageFacts> {
    let package_root = RepoPath::resolve_os_path(root, package.trim_end_matches(['/', '\\']));
    parse_package_at_root(package_root, all_files, sources)
}

pub(super) fn parse_package_at_root(
    package_root: PathBuf,
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
) -> Option<super::SwiftPackageFacts> {
    let manifest_paths = discover_manifest_paths(&package_root, all_files);
    let manifest = select_primary_manifest(&package_root, &manifest_paths)
        .unwrap_or_else(|| package_root.join("Package.swift"));
    let source = SourceStore::read_optional(sources, &manifest)?;
    let norm = crate::codebase::ts_resolver::normalize_path;
    let targets = super::manifest::parse_manifest_targets(&source)
        .into_iter()
        .map(|mut t| {
            t.roots
                .iter_mut()
                .for_each(|r| *r = package_root.join(norm(r.as_path())));
            (t.name.clone(), t)
        })
        .collect();
    Some(super::SwiftPackageFacts {
        package_root,
        manifest_paths,
        local_package_paths: super::manifest::parse_local_package_paths(&source),
        local_package_bindings: super::manifest::parse_local_package_bindings(&source),
        products: super::manifest::parse_manifest_products(&source),
        targets,
        xcode: None,
    })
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
