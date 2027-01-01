//! Whether `node_modules` answers a bare specifier, as TypeScript looks it up
//! after an alias or `baseUrl` found no file.
use super::{contained, exports, package_name};
use crate::source_access::{JsonLoadError, SourceAccess};
use crate::ts_resolver::{
    emitted_fallback_candidates, emitted_source_candidates, resolve_import,
    strip_specifier_query_fragment, TsConfig,
};
use no_mistakes_invocation::RepoPath;
use serde_json::Value;
use std::io::ErrorKind;
use std::path::Path;

/// What the `node_modules` folders above a file hold for a specifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstalledPackage {
    /// The package is installed and has the path, or cannot be judged (such as unreadable metadata or `typesVersions`).
    Found,
    /// The package is installed, but has no such path.
    MissingPath,
    NotInstalled,
}

/// Look `specifier` up in every `node_modules` above `importer`, as the package
/// itself and as its `@types` package.
pub fn installed_package(
    specifier: &str,
    importer: &Path,
    sources: &dyn SourceAccess,
) -> InstalledPackage {
    let Some((name, subpath, types_name)) = package_name(strip_specifier_query_fragment(specifier))
    else {
        return InstalledPackage::NotInstalled;
    };
    let mut answer = InstalledPackage::NotInstalled;
    for directory in importer.ancestors().skip(1) {
        let modules = directory.join("node_modules");
        for package in [
            modules.join(&name),
            modules.join("@types").join(&types_name),
        ] {
            if !package.is_dir() {
                continue;
            }
            if has_path(&package, &subpath, importer, sources) {
                return InstalledPackage::Found;
            }
            answer = InstalledPackage::MissingPath;
        }
    }
    answer
}

/// A file that `exports` names for the path exists, or the path itself does.
/// `moduleResolution: node` reads the path even where `exports` hides it.
fn has_path(package: &Path, subpath: &str, importer: &Path, sources: &dyn SourceAccess) -> bool {
    match sources.parse_json_path(&RepoPath::resolve_os_path(package, "package.json")) {
        Ok(manifest) => {
            // A `typesVersions` map depends on the compiler version.
            if manifest.get("typesVersions").is_some()
                || manifest
                    .get("exports")
                    .is_some_and(|value| exports_have(package, value, subpath))
            {
                return true;
            }
        }
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        // A manifest that cannot be read does not prove that the path is missing.
        Err(_) => return true,
    }
    let path = RepoPath::resolve_os_path(package, subpath);
    let resolves = |file: &Path| {
        file.to_str()
            .is_some_and(|file| resolve_import(file, importer, &TsConfig::default()).is_some())
    };
    if resolves(&path) {
        return true;
    }
    // A nested manifest may name a non-index entry. Its presence alone is
    // insufficient when that entry and the normal index fallbacks are gone.
    if !path.is_dir() {
        return false;
    }
    let nested = RepoPath::resolve_os_path(&path, "package.json");
    match sources.parse_json_path(&nested) {
        Ok(manifest) => {
            manifest.get("typesVersions").is_some()
                || ["types", "typings", "main"].iter().any(|field| {
                    manifest
                        .get(field)
                        .and_then(Value::as_str)
                        .is_some_and(|entry| resolves(&RepoPath::resolve_os_path(&path, entry)))
                })
        }
        Err(JsonLoadError::Io(error)) => error.kind() != ErrorKind::NotFound,
        Err(_) => true,
    }
}

/// A target that cannot be read, such as an array, does not prove that the path is
/// missing.
fn exports_have(package: &Path, value: &Value, subpath: &str) -> bool {
    let Ok(files) = exports::subpath_files(value, subpath) else {
        return true;
    };
    files.iter().any(|file| {
        contained(package, file, true).map_or(true, |path| is_module_or_its_source(&path))
    })
}

/// TypeScript takes a target as written and adds no extension to it. An emitted
/// `.js` name also stands for its source or declaration file.
fn is_module_or_its_source(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let extension = extension.unwrap_or_default();
    path.is_file()
        || emitted_source_candidates(extension)
            .iter()
            .chain(emitted_fallback_candidates(extension))
            .any(|candidate| path.with_extension(&candidate[1..]).is_file())
}

impl crate::ts_resolver::ImportResolver<'_> {
    /// A runtime package owns its subpaths even when its exports hide them.
    /// An outer copy or declaration package cannot supply the missing runtime value.
    pub fn rejects_runtime_subpath(
        &self,
        specifier: &str,
        importer: &Path,
        sources: &dyn SourceAccess,
    ) -> bool {
        use crate::workspace_resolution::TypeScriptResolutionMode::{Bundler, Node16, NodeNext};
        if !matches!(self.module_resolution, Bundler | Node16 | NodeNext) {
            return false;
        }
        let Some((name, subpath, _)) = package_name(strip_specifier_query_fragment(specifier))
            .filter(|(_, path, _)| !path.is_empty())
        else {
            return false;
        };
        for dir in importer.ancestors().skip(1) {
            let package = dir.join("node_modules").join(&name);
            if package.is_dir() {
                return sources
                    .parse_json_path(&RepoPath::resolve_os_path(&package, "package.json"))
                    .ok()
                    .and_then(|manifest| {
                        exports::subpath_files(manifest.get("exports")?, &subpath).ok()
                    })
                    .is_some_and(|files| files.is_empty());
            }
        }
        false
    }
}
