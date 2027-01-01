//! Whether `node_modules` answers a bare specifier, as TypeScript looks it up
//! after an alias or `baseUrl` found no file.
use super::installed_package_subpath::{probe_path, DiskProbeOptions};
use super::{contained, exports, package_name};
use crate::source_access::{JsonLoadError, SourceAccess};
use crate::ts_resolver::{
    emitted_fallback_candidates, emitted_source_candidates, probe_module_suffixes,
    strip_specifier_query_fragment,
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
    installed_package_with_options(specifier, importer, DiskProbeOptions::default(), sources)
}

/// Look `specifier` up in every `node_modules` above `importer`, as the package
/// itself and as its `@types` package, honoring `options` for disk probes.
pub fn installed_package_with_options(
    specifier: &str,
    importer: &Path,
    options: DiskProbeOptions<'_>,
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
            if has_path(&package, &subpath, importer, options, sources) {
                return InstalledPackage::Found;
            }
            answer = InstalledPackage::MissingPath;
        }
    }
    answer
}

/// A file that `exports` names for the path exists, or the path itself does.
/// `moduleResolution: node` reads the path even where `exports` hides it.
fn has_path(
    package: &Path,
    subpath: &str,
    importer: &Path,
    options: DiskProbeOptions<'_>,
    sources: &dyn SourceAccess,
) -> bool {
    match sources.parse_json_path(&RepoPath::resolve_os_path(package, "package.json")) {
        Ok(manifest) => {
            if manifest.get("typesVersions").is_some()
                || manifest
                    .get("exports")
                    .filter(|v| !v.is_null())
                    .is_some_and(|v| exports_have(package, v, subpath, options.module_suffixes))
            {
                return true;
            }
        }
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return true,
    }
    has_disk_subpath(package, subpath, importer, options, sources)
}

pub(super) fn has_disk_subpath(
    package: &Path,
    subpath: &str,
    importer: &Path,
    options: DiskProbeOptions<'_>,
    sources: &dyn SourceAccess,
) -> bool {
    let path = RepoPath::resolve_os_path(package, subpath);
    let resolves = |file: &Path| probe_path(file, importer, options);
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
pub(super) fn exports_have(
    package: &Path,
    value: &Value,
    subpath: &str,
    module_suffixes: Option<&[String]>,
) -> bool {
    let Ok(files) = exports::subpath_files(value, subpath) else {
        return true;
    };
    files.iter().any(|file| {
        contained(package, file, true)
            .map_or(true, |p| is_module_or_its_source(&p, module_suffixes))
    })
}

/// TypeScript takes a target as written and adds no extension to it. An emitted
/// `.js` name also stands for its source or declaration file.
fn is_module_or_its_source(path: &Path, module_suffixes: Option<&[String]>) -> bool {
    let exists = |candidate: &Path| {
        candidate.is_file()
            || module_suffixes.is_some_and(|suffixes| {
                probe_module_suffixes(candidate, suffixes, Path::is_file).is_some()
            })
    };
    let extension = path.extension().and_then(|extension| extension.to_str());
    let extension = extension.unwrap_or_default();
    exists(path)
        || emitted_source_candidates(extension)
            .iter()
            .chain(emitted_fallback_candidates(extension))
            .any(|candidate| exists(&path.with_extension(&candidate[1..])))
}
