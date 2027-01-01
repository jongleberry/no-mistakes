//! Installed-package subpath checks for modern TypeScript resolution modes.
use super::installed_package::{exports_have, has_disk_subpath};
use super::package_name;
use crate::source_access::{JsonLoadError, SourceAccess};
use crate::ts_resolver::{
    alternate_node_builtin_specifier, strip_specifier_query_fragment, ImportResolver,
};
use crate::workspace_resolution::TypeScriptResolutionMode::{Bundler, Node16, NodeNext};
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubpathState {
    /// Provided or unjudgeable (unreadable manifest, `typesVersions`, unreadable `exports`).
    Provided,
    /// Manifest declares `exports` and no matching target file exists; blocks outer copies.
    BlockedByExports,
    /// No `exports` or `typesVersions`, and no matching file exists on disk here.
    MissingOnDisk,
}

fn package_subpath_state(
    package: &Path,
    subpath: &str,
    importer: &Path,
    sources: &dyn SourceAccess,
) -> SubpathState {
    match sources.parse_json_path(&RepoPath::resolve_os_path(package, "package.json")) {
        Ok(manifest) => {
            if let Some(exports) = manifest.get("exports") {
                return if exports_have(package, exports, subpath) {
                    SubpathState::Provided
                } else {
                    SubpathState::BlockedByExports
                };
            }
            if manifest.get("typesVersions").is_some() {
                return SubpathState::Provided;
            }
        }
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return SubpathState::Provided,
    }
    if has_disk_subpath(package, subpath, importer, sources) {
        SubpathState::Provided
    } else {
        SubpathState::MissingOnDisk
    }
}

fn lookup_subpath(
    folder: impl Fn(&Path) -> PathBuf,
    subpath: &str,
    importer: &Path,
    sources: &dyn SourceAccess,
) -> Option<SubpathState> {
    let mut found = None;
    for dir in importer.ancestors().skip(1) {
        let package = folder(&dir.join("node_modules"));
        if !package.is_dir() {
            continue;
        }
        let state = package_subpath_state(&package, subpath, importer, sources);
        if state != SubpathState::MissingOnDisk {
            return Some(state);
        }
        found = Some(state);
    }
    found
}

impl ImportResolver<'_> {
    /// Rejects subpaths missing from installed packages in modern resolution modes.
    /// Runtime imports stop at the nearest package when its `exports` block the subpath;
    /// erased imports also check matching `@types` packages.
    pub fn rejects_installed_subpath(
        &self,
        specifier: &str,
        erased: bool,
        importer: &Path,
        sources: &dyn SourceAccess,
    ) -> bool {
        if !matches!(self.module_resolution, Bundler | Node16 | NodeNext)
            || specifier.starts_with("node:")
            || specifier.starts_with("bun:")
            || alternate_node_builtin_specifier(specifier).is_some()
        {
            return false;
        }
        let Some((name, subpath, types_name)) =
            package_name(strip_specifier_query_fragment(specifier))
                .filter(|(_, path, _)| !path.is_empty())
        else {
            return false;
        };
        match lookup_subpath(|nm| nm.join(&name), &subpath, importer, sources) {
            None | Some(SubpathState::Provided) => false,
            Some(_) if erased && !name.starts_with("@types/") => {
                lookup_subpath(
                    |nm| nm.join("@types").join(&types_name),
                    &subpath,
                    importer,
                    sources,
                ) != Some(SubpathState::Provided)
            }
            Some(_) => true,
        }
    }
}
