use super::manifest::{
    parse_local_package_bindings, parse_local_package_paths, parse_manifest_products,
    parse_manifest_targets,
};
use super::manifest_files::{self, SwiftToolchainVersion};
use super::types::SwiftPackageFacts;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn parse_package(
    root: &Path,
    package: &str,
    all_files: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: Option<&SourceStore>,
    unread_files: &mut BTreeSet<PathBuf>,
) -> Option<SwiftPackageFacts> {
    let package_root = RepoPath::resolve_os_path(root, package.trim_end_matches(['/', '\\']));
    let manifest_paths = manifest_files::discover_manifest_paths(&package_root, all_files);
    let manifest = manifest_files::resolve_package_manifest(
        &package_root,
        &manifest_paths,
        toolchain_version,
        sources,
    )?;
    let Some(source) = SourceStore::read_optional(sources, &manifest) else {
        if manifest_paths.contains(&manifest) {
            unread_files.insert(manifest);
        }
        return None;
    };
    let norm = crate::codebase::ts_resolver::normalize_path;
    let targets = parse_manifest_targets(&source)
        .into_iter()
        .map(|mut t| {
            t.roots
                .iter_mut()
                .for_each(|r| *r = package_root.join(norm(r.as_path())));
            (t.name.clone(), t)
        })
        .collect();
    Some(SwiftPackageFacts {
        package_root,
        manifest_paths,
        local_package_paths: parse_local_package_paths(&source),
        local_package_bindings: parse_local_package_bindings(&source),
        products: parse_manifest_products(&source),
        targets,
    })
}
