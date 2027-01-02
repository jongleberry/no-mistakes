//! What else can provide a bare import whose alias has no file. TypeScript goes on
//! to `node_modules` then, so the alias alone does not make the import wrong.
use crate::codebase::ts_resolver::alternate_node_builtin_specifier;
use crate::codebase::ts_resolver::declarations_package::{
    installed_package_with_options, DiskProbeOptions, InstalledPackage,
};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::{package_name_and_subpath, IndexedWorkspaceMap};
use std::path::Path;

pub(super) fn is_provided_without_alias(
    specifier: &str,
    importing_file: &Path,
    workspace: &IndexedWorkspaceMap,
    sources: &SourceStore,
    options: DiskProbeOptions<'_>,
) -> bool {
    if is_runtime_builtin(specifier) {
        return true;
    }
    match installed_package_with_options(specifier, importing_file, options, sources) {
        InstalledPackage::Found => true,
        InstalledPackage::MissingPath => false,
        // A checkout without an install, or a package manager without `node_modules`.
        InstalledPackage::NotInstalled => is_declared(specifier, importing_file, workspace),
    }
}

fn is_runtime_builtin(specifier: &str) -> bool {
    specifier.starts_with("node:")
        || specifier.starts_with("bun:")
        || alternate_node_builtin_specifier(specifier).is_some()
}

/// A `package.json` above the file names the package as a dependency.
fn is_declared(specifier: &str, importing_file: &Path, workspace: &IndexedWorkspaceMap) -> bool {
    let Some((package, _)) = package_name_and_subpath(specifier) else {
        return false;
    };
    importing_file.ancestors().skip(1).any(|directory| {
        workspace
            .manifest_dependency_names(&directory.join("package.json"))
            .is_some_and(|names| names.contains(&package))
    })
}
